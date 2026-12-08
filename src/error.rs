use std::fmt;
use std::io;

use nix::errno::Errno;

/// Why something failed. The status follows from it, in one table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    /// 1: `cd` or `pwd` failed, a line wasn't text, or starting failed.
    Failed,
    /// 1: `exit` with more than one argument (FR-022). Unlike `Failed`, it ends
    /// piped input (`Input::ends_at`).
    ExitTooMany,
    /// 2: a malformed line, or `exit` with an argument that isn't a number (FR-010,
    /// FR-022).
    Usage,
    /// 126: found, but can't be run (FR-017).
    CannotRun,
    /// 127: not found (FR-017).
    NotFound,
    /// 128: input couldn't be read (FR-031).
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

/// The one error type, printed as `tarnish: {message}` (FR-027). It has no
/// `From<io::Error>`, so `?` on an io result doesn't compile until the error
/// says what tarnish was doing and to which path (AGENTS.md, Errors).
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

/// The OS's wording for an io error, without Rust's ` (os error N)` (decision 7).
pub fn reason(e: &io::Error) -> String {
    match e.raw_os_error() {
        Some(n) => Errno::from_raw(n).desc().to_owned(),
        None => e.to_string(),
    }
}
