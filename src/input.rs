use std::fs::File;
use std::io::{self, Read};
use std::os::fd::AsFd;

use nix::fcntl::{FcntlArg, OFlag, fcntl};

use crate::error::{AppError, ErrorCode, err, reason};

/// Where lines come from, decided once at start.
pub enum Input {
    /// No prompt, no editing (FR-002). A duplicate of stdin, read one byte at a
    /// time, so a program tarnish starts reads from right after this line
    /// (architecture decision 13).
    Pipe(File),
}

/// What one read gave back.
pub enum Next {
    Line(String),
    /// The end of piped input.
    End,
}

impl Input {
    /// `Pipe` over `io::stdin().as_fd().try_clone_to_owned()`.
    pub fn open() -> Result<Self, AppError> {
        let stdin = io::stdin()
            .as_fd()
            .try_clone_to_owned()
            .map_err(|e| err!(Failed, "duplicating stdin: {}", reason(&e)))?;
        Ok(Self::Pipe(File::from(stdin)))
    }

    /// Waits for the next line. An `Err` is one bad line, or input that can't be
    /// read (`Unreadable`); `ends_at` says which of them end tarnish.
    pub fn read(&mut self) -> Result<Next, AppError> {
        match self {
            Self::Pipe(pipe) => read_piped(pipe),
        }
    }

    /// Whether tarnish ends at an error with this code instead of reading on (POSIX
    /// 2.8.1). Input that can't be read ends any shell. Piped input is a script, and
    /// a script also ends at a line that doesn't parse and at a failed `exit`, the
    /// one special builtin tarnish has (FR-002, FR-022, FR-031).
    pub fn ends_at(&self, code: ErrorCode) -> bool {
        match self {
            Self::Pipe(_) => matches!(
                code,
                ErrorCode::Usage | ErrorCode::ExitTooMany | ErrorCode::Unreadable
            ),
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
