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
    /// stdin and stderr are both terminals: a prompt, line editing and history.
    /// Boxed, since the editor is much larger than `Pipe`'s file.
    Terminal(Box<DefaultEditor>),
    /// Anything else: stdin, read one byte at a time so a program tarnish starts
    /// reads on from right after this line.
    Pipe(File),
}

/// What one read gave back.
pub enum Next {
    Line(String),
    /// Ctrl-D on an empty line, or the end of piped input.
    End,
}

impl Input {
    /// `Terminal` when stdin and stderr are both terminals, as POSIX defines an
    /// interactive shell, otherwise `Pipe`.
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

    /// Waits for the next line. `last` only feeds the prompt.
    pub fn read(&mut self, last: u8) -> Result<Next, AppError> {
        // A program tarnish ran may have left stdin nonblocking, and then the next
        // read fails with "try again".
        set_blocking(io::stdin())?;
        match self {
            Self::Terminal(editor) => read_typed(editor, last),
            Self::Pipe(pipe) => read_piped(pipe),
        }
    }

    /// Whether an error with this code ends tarnish. Piped input is a script, and
    /// POSIX ends a script at a line that doesn't parse or a failed `exit`. At a
    /// terminal the user fixes the line and carries on.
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

/// Nothing reads it; having a handler at all is what matters.
static CAUGHT: AtomicBool = AtomicBool::new(false);

/// Keeps Ctrl-C, `Ctrl-\` and `kill` from ending an interactive tarnish, as POSIX
/// asks. A handler, unlike ignoring the signal, resets when a program starts, so
/// the program still stops.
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
        // 500 lines, repeats included, as bash keeps.
        .max_history_size(500)
        .map_err(failed)?
        .history_ignore_dups(false)
        .map_err(failed)?
        // Draw on the terminal, not stdout, so the prompt stays out of `tarnish > out.txt`.
        .behavior(Behavior::PreferTerm)
        // Start a fresh line when output didn't end with one, instead of drawing over it.
        .check_cursor_position(true)
        // Run pasted lines one at a time; bracketed paste hands them back as one.
        .bracketed_paste(false)
        .build();
    DefaultEditor::with_config(config).map_err(failed)
}

/// `~/src [1] $ `: the current folder, the last status unless it's 0, then `$`. A
/// folder that's been removed is left out.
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

/// `dir` with `HOME` written as `~`, as bash's `\w` writes it, which leaves a `HOME`
/// of `/` or nothing alone.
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
                // Say why tarnish is going away, as bash does.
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

/// One piped line, read a byte at a time up to its `\n`. A line that isn't text
/// fails on its own.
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
            // Whoever started tarnish can make the pipe nonblocking while tarnish waits.
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => set_blocking(pipe)?,
            // POSIX asks for a message and 128 here, where bash stops quietly.
            Err(e) => return Err(err!(Unreadable, "reading input: {}", reason(&e))),
        }
    }
    // POSIX says shell input is text with no NUL byte.
    if line.contains(&0) {
        return Err(err!(Failed, "input has a NUL byte"));
    }
    String::from_utf8(line)
        .map(Next::Line)
        .map_err(|_| err!(Failed, "input is not valid UTF-8"))
}

/// Clears `O_NONBLOCK`, so a read waits for input. The flag lives on the pipe or
/// terminal, which every program tarnish starts shares.
fn set_blocking(input: impl AsFd) -> Result<(), AppError> {
    let failed = |errno: nix::Error| err!(Unreadable, "reading input: {}", errno.desc());
    let flags = OFlag::from_bits_retain(fcntl(&input, FcntlArg::F_GETFL).map_err(failed)?);
    fcntl(&input, FcntlArg::F_SETFL(flags - OFlag::O_NONBLOCK)).map_err(failed)?;
    Ok(())
}
