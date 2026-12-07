use std::env;
use std::fs::File;
use std::io::{self, IsTerminal, Read, Write};
use std::os::fd::AsFd;
use std::path::Path;

use nix::fcntl::{FcntlArg, OFlag, fcntl};
use rustyline::config::Behavior;
use rustyline::error::ReadlineError;
use rustyline::{Config, DefaultEditor};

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
    /// Ctrl-C at the prompt: the half-typed line is dropped, status unchanged (FR-025).
    Interrupted,
    /// Ctrl-D on an empty line, after writing `exit` to stderr (FR-023, D-5), or the
    /// end of piped input.
    End,
}

impl Input {
    /// `Terminal` when stdin and stderr are both terminals, as POSIX `sh` defines an
    /// interactive shell, otherwise `Pipe` over `io::stdin().as_fd().try_clone_to_owned()`.
    pub fn open() -> Result<Self, AppError> {
        #[expect(
            clippy::disallowed_methods,
            reason = "asks whether stderr is a terminal; writes nothing to it"
        )]
        let interactive = io::stdin().is_terminal() && io::stderr().is_terminal();
        if interactive {
            // The editor draws on the terminal itself, not on stdout, so the prompt and
            // the line being edited stay out of `tarnish > out.txt`, as they do in bash.
            // It draws the prompt from the start of the line, so when a program's output
            // didn't end with a newline, it moves to a fresh line first instead of
            // drawing over that output.
            let config = Config::builder()
                .auto_add_history(true)
                .behavior(Behavior::PreferTerm)
                .check_cursor_position(true)
                .build();
            let editor = DefaultEditor::with_config(config)
                .map_err(|e| err!(Failed, "starting the line editor: {}", readline_reason(&e)))?;
            return Ok(Self::Terminal(Box::new(editor)));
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
        match self {
            Self::Terminal(editor) => match editor.readline(&prompt(last)) {
                Ok(line) => Ok(Next::Line(line)),
                Err(ReadlineError::Interrupted) => Ok(Next::Interrupted),
                Err(ReadlineError::Eof) => {
                    // bash says why it went away, and says it on stderr (D-5).
                    #[expect(
                        clippy::disallowed_methods,
                        reason = "Ctrl-D's `exit` isn't an error, so it doesn't go through report"
                    )]
                    writeln!(io::stderr(), "exit").ok();
                    Ok(Next::End)
                }
                Err(e) => Err(err!(Unreadable, "reading input: {}", readline_reason(&e))),
            },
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

/// `~/src [1] $ `, built fresh from the current folder, `HOME` and the last status
/// (FR-024). Like bash's `\w`, a `HOME` of `/` or nothing isn't written as `~`, and an
/// unset `HOME` leaves the full path. A current folder that no longer exists is
/// left out, since tarnish keeps no path to show in its place.
fn prompt(last: u8) -> String {
    let mut prompt = String::new();
    if let Ok(dir) = env::current_dir() {
        let home = env::var_os("HOME").filter(|home| !home.is_empty() && home != "/");
        match home.as_deref().and_then(|home| dir.strip_prefix(home).ok()) {
            Some(below) if below == Path::new("") => prompt.push('~'),
            Some(below) => prompt.push_str(&format!("~/{}", below.display())),
            None => prompt.push_str(&dir.display().to_string()),
        }
        prompt.push(' ');
    }
    if last != 0 {
        prompt.push_str(&format!("[{last}] "));
    }
    prompt.push_str("$ ");
    prompt
}

/// The OS's wording when rustyline's error came from the OS, as `reason` gives it.
fn readline_reason(e: &ReadlineError) -> String {
    match e {
        ReadlineError::Io(e) => reason(e),
        ReadlineError::Errno(errno) => errno.desc().to_owned(),
        e => e.to_string(),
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
            // Whoever started tarnish, or a program it ran, left the pipe nonblocking,
            // so an empty pipe answers "try again". bash and dash switch it back and
            // read again (FR-031).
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

/// Clears `O_NONBLOCK`, so a read on an empty pipe waits for more. The flag belongs to
/// the pipe, which tarnish shares with every program it starts, so it can come back
/// after any program runs.
fn set_blocking(pipe: &File) -> Result<(), AppError> {
    let failed = |errno: nix::Error| err!(Unreadable, "reading input: {}", errno.desc());
    let flags = OFlag::from_bits_retain(fcntl(pipe, FcntlArg::F_GETFL).map_err(failed)?);
    fcntl(pipe, FcntlArg::F_SETFL(flags - OFlag::O_NONBLOCK)).map_err(failed)?;
    Ok(())
}
