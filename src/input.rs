use std::env;
use std::fs::File;
use std::io::{self, IsTerminal, Read, Write};
use std::os::fd::AsFd;
use std::path::Path;
use std::sync::atomic::AtomicBool;

use nix::fcntl::{FcntlArg, OFlag, fcntl};
use rustyline::config::Behavior;
use rustyline::error::ReadlineError;
use rustyline::{Config, DefaultEditor};
use signal_hook::consts::{SIGINT, SIGQUIT, SIGTERM};
use signal_hook::flag;

use crate::error::{AppError, ErrorCode, err, reason};

/// Where lines come from, decided once at start.
pub enum Input {
    /// stdin and stderr are both terminals: prompt, line editing, and this session's
    /// history, kept by rustyline with `auto_add_history` (FR-001). Boxed: the editor
    /// is large next to `Pipe`'s one file handle.
    Terminal(Box<DefaultEditor>),
    /// Anything else: no prompt, no editing (FR-002). A duplicate of stdin, read one
    /// byte at a time, so a program tarnish starts reads from right after this line
    /// (architecture decision 13).
    Pipe(File),
}

/// What one read gave back.
pub enum Next {
    Line(String),
    /// Ctrl-D on an empty line, after writing `exit` to stderr (FR-023, D-5), or the
    /// end of piped input.
    End,
}

impl Input {
    /// `Terminal` when stdin and stderr are both terminals, as POSIX `sh` defines an
    /// interactive shell, otherwise `Pipe` over `io::stdin().as_fd().try_clone_to_owned()`.
    /// An interactive tarnish also catches the signals it has to survive.
    pub fn open() -> Result<Self, AppError> {
        #[expect(
            clippy::disallowed_methods,
            reason = "asks whether stderr is a terminal; writes nothing to it"
        )]
        let interactive = io::stdin().is_terminal() && io::stderr().is_terminal();
        if interactive {
            catch_signals()?;
            return Ok(Self::Terminal(Box::new(editor()?)));
        }
        let stdin = io::stdin()
            .as_fd()
            .try_clone_to_owned()
            .map_err(|e| err!(Failed, "duplicating stdin: {}", reason(&e)))?;
        Ok(Self::Pipe(File::from(stdin)))
    }

    /// Waits for the next line. `last` only feeds the prompt. An `Err` is one bad
    /// line, or input that can't be read (`Unreadable`): at a terminal, any rustyline
    /// error other than Ctrl-C and Ctrl-D. `ends_at` says which of them end tarnish.
    pub fn read(&mut self, last: u8) -> Result<Next, AppError> {
        // A program tarnish ran may have left stdin nonblocking, and the next one to
        // read it would fail with "try again". POSIX `sh` turns blocking reads back on
        // (STDIN), and bash, zsh and dash hand the next program a blocking stdin.
        set_blocking(io::stdin())?;
        match self {
            Self::Terminal(editor) => read_typed(editor, last),
            Self::Pipe(pipe) => read_piped(pipe),
        }
    }

    /// Whether tarnish ends at an error with this code instead of reading on (POSIX
    /// 2.8.1). Input that can't be read ends any shell. Piped input is a script, and
    /// a script also ends at a line that doesn't parse and at a failed `exit`, the
    /// one special builtin tarnish has (FR-002, FR-022, FR-031). At a terminal, the
    /// user fixes the line and carries on.
    pub fn ends_at(&self, code: ErrorCode) -> bool {
        match self {
            Self::Terminal(_) => code == ErrorCode::Unreadable,
            Self::Pipe(_) => matches!(
                code,
                ErrorCode::Usage | ErrorCode::ExitTooMany | ErrorCode::Unreadable
            ),
        }
    }
}

/// The flag `catch_signals`'s handlers raise. Nothing reads it: what matters is that
/// tarnish has a handler at all.
static CAUGHT: AtomicBool = AtomicBool::new(false);

/// Catches SIGINT (Ctrl-C), SIGQUIT (`Ctrl-\`) and SIGTERM (`kill`'s default) and does
/// nothing with them, as POSIX asks of an interactive shell (`sh`, ASYNCHRONOUS
/// EVENTS). Ctrl-C and `Ctrl-\` reach every process in the terminal's foreground
/// group, tarnish included. A handler, unlike ignoring the signal, isn't passed on, so
/// the program tarnish starts still gets the default action and stops (decision 6).
/// rustyline swaps in its own SIGINT handler while it reads a line, so `kill -INT` at
/// the prompt drops the line as in bash, then puts this one back. From a pipe tarnish
/// catches nothing, so Ctrl-C ends it along with the program, as it ends bash.
fn catch_signals() -> Result<(), AppError> {
    for signal in [SIGINT, SIGQUIT, SIGTERM] {
        flag::register(signal, &CAUGHT)
            .map_err(|e| err!(Failed, "catching signals: {}", reason(&e)))?;
    }
    Ok(())
}

/// rustyline's editor, set up to behave like bash's line editing.
fn editor() -> Result<DefaultEditor, AppError> {
    let failed =
        |e: ReadlineError| err!(Failed, "starting the line editor: {}", readline_reason(&e));
    let config = Config::builder()
        .auto_add_history(true)
        // bash keeps 500 lines, repeats included. rustyline keeps 100 and drops a line
        // that repeats the one before, and POSIX asks for at least 128.
        .max_history_size(500)
        .map_err(failed)?
        .history_ignore_dups(false)
        .map_err(failed)?
        // The editor draws on the terminal itself, not on stdout, so the prompt and the
        // line being edited stay out of `tarnish > out.txt`, as they do in bash.
        .behavior(Behavior::PreferTerm)
        // It draws the prompt from the start of the line, so when a program's output
        // didn't end with a newline, it moves to a fresh line first instead of drawing
        // over that output.
        .check_cursor_position(true)
        // Pasted lines arrive as if typed, so each one runs as its newline comes in, as
        // in macOS's bash. With bracketed paste on, rustyline would hand them back as
        // one line, newlines and all.
        .bracketed_paste(false)
        .build();
    DefaultEditor::with_config(config).map_err(failed)
}

/// `~/src [1] $ `, built fresh from the current folder, `HOME` and the last status
/// (FR-024). Like bash's `\w`, a `HOME` of `/` or nothing isn't written as `~`, and an
/// unset `HOME` leaves the full path. A current folder that no longer exists is
/// left out, since tarnish keeps no path to show in its place.
fn prompt(last: u8) -> String {
    let dir = env::current_dir()
        .map(|dir| format!("{} ", with_tilde(&dir)))
        .unwrap_or_default();
    let status = if last == 0 {
        String::new()
    } else {
        format!("[{last}] ")
    };
    format!("{dir}{status}$ ")
}

/// `dir` with `HOME` written as `~`, as bash's `\w` writes it.
fn with_tilde(dir: &Path) -> String {
    let home = env::var_os("HOME").filter(|home| !home.is_empty() && home != "/");
    match home.and_then(|home| dir.strip_prefix(home).ok()) {
        Some(below) if below == Path::new("") => "~".into(),
        Some(below) => format!("~/{}", below.display()),
        None => dir.display().to_string(),
    }
}

/// The OS's wording when rustyline's error came from the OS, as `reason` gives it.
fn readline_reason(e: &ReadlineError) -> String {
    match e {
        ReadlineError::Io(e) => reason(e),
        ReadlineError::Errno(errno) => errno.desc().to_owned(),
        e => e.to_string(),
    }
}

/// One typed line. Ctrl-C drops the half-typed line and asks again.
fn read_typed(editor: &mut DefaultEditor, last: u8) -> Result<Next, AppError> {
    loop {
        match editor.readline(&prompt(last)) {
            Ok(line) => return Ok(Next::Line(line)),
            Err(ReadlineError::Interrupted) => {}
            Err(ReadlineError::Eof) => {
                // bash says why it went away, and says it on stderr (D-5).
                #[expect(
                    clippy::disallowed_methods,
                    reason = "Ctrl-D's `exit` isn't an error, so it doesn't go through report"
                )]
                writeln!(io::stderr(), "exit").ok();
                return Ok(Next::End);
            }
            Err(e) => return Err(err!(Unreadable, "reading input: {}", readline_reason(&e))),
        }
    }
}

/// One piped line, read a byte at a time up to its `\n`. A line that isn't valid
/// UTF-8, or that holds a NUL byte, is an error for that line only (D-4, A-4). A
/// failed read is `Unreadable`, but a read that comes back `WouldBlock` hasn't failed.
fn read_piped(pipe: &File) -> Result<Next, AppError> {
    let mut line = Vec::new();
    #[expect(
        clippy::unbuffered_bytes,
        reason = "a buffer would read past this line, into what the next program reads"
    )]
    let mut bytes = pipe.bytes();
    loop {
        match bytes.next().transpose() {
            Ok(Some(b'\n')) => break,
            Ok(Some(byte)) => line.push(byte),
            Ok(None) if line.is_empty() => return Ok(Next::End),
            // The last line may end without a `\n`.
            Ok(None) => break,
            // `read` turned blocking reads on, but whoever started tarnish can switch the
            // pipe back to nonblocking while tarnish waits on it, and then an empty
            // pipe answers "try again". bash and dash switch it back and read again
            // (FR-031).
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => set_blocking(pipe)?,
            // POSIX asks for a message and 128 here (2.8.1, and `sh`, EXIT STATUS),
            // where bash, zsh and dash stop quietly.
            Err(e) => return Err(err!(Unreadable, "reading input: {}", reason(&e))),
        }
    }
    // POSIX: shell input "shall consist of characters and shall not contain the NUL
    // character" (sh, INPUT FILES). A line that breaks either half fails on its own.
    if line.contains(&0) {
        return Err(err!(Failed, "input has a NUL byte"));
    }
    String::from_utf8(line)
        .map(Next::Line)
        .map_err(|_| err!(Failed, "input is not valid UTF-8"))
}

/// Clears `O_NONBLOCK`, so a read with nothing to read waits for more. The flag
/// belongs to stdin's pipe or terminal, which tarnish shares with every program it
/// starts, so it can come back after any program runs.
fn set_blocking(input: impl AsFd) -> Result<(), AppError> {
    let failed = |errno: nix::Error| err!(Unreadable, "reading input: {}", errno.desc());
    let flags = OFlag::from_bits_retain(fcntl(&input, FcntlArg::F_GETFL).map_err(failed)?);
    fcntl(&input, FcntlArg::F_SETFL(flags - OFlag::O_NONBLOCK)).map_err(failed)?;
    Ok(())
}
