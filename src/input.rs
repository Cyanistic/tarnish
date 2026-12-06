use std::fs::File;
use std::io::{self, Read};
use std::os::fd::AsFd;

use crate::error::{AppError, err, reason};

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
    /// The end of piped input. A failed read counts as the end too, as it does
    /// in bash, zsh and dash.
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

    /// Waits for the next line. An `Err` is one bad line, and the next read goes on;
    /// a failed read is `Next::End`.
    pub fn read(&mut self) -> Result<Next, AppError> {
        match self {
            Self::Pipe(pipe) => read_piped(pipe),
        }
    }
}

/// One piped line, read a byte at a time up to its `\n`. A line that isn't valid
/// UTF-8, or that holds a NUL byte, is an error for that line only (D-4, A-4).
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
            // bash, zsh and dash all stop quietly here, with the last status.
            Err(_) => return Ok(Next::End),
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
