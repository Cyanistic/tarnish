use std::fmt;
use std::io;

use nix::errno::Errno;

/// Why something failed, and the status that sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    Failed,
    Usage,
    CannotRun,
    NotFound,
}

impl ErrorCode {
    pub fn status(self) -> u8 {
        match self {
            Self::Failed => 1,
            Self::Usage => 2,
            Self::CannotRun => 126,
            Self::NotFound => 127,
        }
    }
}

/// The one error type. Printed as `tarnish: {message}`.
#[derive(Debug)]
pub struct AppError {
    code: ErrorCode,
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

/// The one place errors are printed: `tarnish: {e}` on stderr.
#[expect(clippy::print_stderr, reason = "the one place errors are printed")]
pub fn report(e: &AppError) {
    eprintln!("tarnish: {e}");
}
