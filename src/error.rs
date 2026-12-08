use std::fmt;
use std::io;

use nix::errno::Errno;

/// Why something failed, which decides the exit status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    /// 1: `cd` or `pwd` failed, a line wasn't text, or starting failed.
    Failed,
    /// 1: `exit` with more than one argument. Unlike `Failed`, it ends piped input.
    ExitTooMany,
    /// 2: a line that doesn't parse, or `exit` with an argument that isn't a number.
    Usage,
    /// 126: found, but can't be run.
    CannotRun,
    /// 127: not found.
    NotFound,
    /// 128: input couldn't be read.
    Unreadable,
}

impl ErrorCode {
    pub fn status(self) -> u8 {
        match self {
            Self::Failed | Self::ExitTooMany => 1,
            Self::Usage => 2,
            Self::CannotRun => 126,
            Self::NotFound => 127,
            Self::Unreadable => 128,
        }
    }
}

/// The one error type, printed as `tarnish: {message}`. It has no
/// `From<io::Error>`, so `?` on an io result doesn't compile until the error
/// says what tarnish was doing and to which path.
#[derive(Debug)]
pub struct AppError {
    code: ErrorCode,
    /// Everything after `tarnish: `.
    message: String,
}

impl AppError {
    pub fn new(code: ErrorCode, message: String) -> Self {
        Self { code, message }
    }

    pub fn code(&self) -> ErrorCode {
        self.code
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

/// `err!(NotFound, "{name}: command not found")`
macro_rules! err {
    ($code:ident, $($fmt:tt)+) => {
        $crate::error::AppError::new($crate::error::ErrorCode::$code, format!($($fmt)+))
    };
}
pub(crate) use err;

/// The OS's wording for an io error, without Rust's ` (os error N)`.
pub fn reason(e: &io::Error) -> String {
    match e.raw_os_error() {
        Some(n) => Errno::from_raw(n).desc().to_owned(),
        None => e.to_string(),
    }
}
