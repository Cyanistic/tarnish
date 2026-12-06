use std::env;
use std::io::{self, Write};
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;

use crate::command::Flow;
use crate::error::{AppError, err, reason};

#[derive(Debug)]
pub enum Builtin {
    Cd(CdTarget),
    Pwd,
    Exit(ExitWith),
}

/// Where `cd` goes. A bare `cd` is `Home`, never a `None`.
#[derive(Debug)]
pub enum CdTarget {
    Home,
    Dir(PathBuf),
}

/// What `exit` ends tarnish with. A bare `exit` is `LastStatus`.
#[derive(Debug)]
pub enum ExitWith {
    LastStatus,
    /// Already wrapped into 0 to 255: `300` is 44, `-1` is 255 (FR-021).
    Status(u8),
}

/// `cd`'s and `pwd`'s arguments without a first `--`. Both follow POSIX's utility
/// syntax guidelines, where `--` only marks the end of the options. `exit` doesn't
/// (POSIX 2.15), so its arguments never come through here.
pub fn operands(args: &[String]) -> &[String] {
    match args {
        [first, rest @ ..] if first == "--" => rest,
        _ => args,
    }
}

/// `[]` is `Home`, `[dir]` is `Dir`; more is `cd: too many arguments`, status 1 (FR-019).
impl TryFrom<&[String]> for CdTarget {
    type Error = AppError;

    fn try_from(args: &[String]) -> Result<Self, AppError> {
        match args {
            [] => Ok(Self::Home),
            [dir] => Ok(Self::Dir(PathBuf::from(dir))),
            _ => Err(err!(Failed, "cd: too many arguments")),
        }
    }
}

/// `[]` is `LastStatus`, `[n]` is `Status`. A non-number is a `Usage` error (2) and
/// more arguments `ExitTooMany` (1). Piped input ends at either (FR-022).
impl TryFrom<&[String]> for ExitWith {
    type Error = AppError;

    fn try_from(args: &[String]) -> Result<Self, AppError> {
        match args {
            [] => Ok(Self::LastStatus),
            // bash, zsh and dash all take a sign and blanks around the number, and
            // bash takes any number that fits in 64 bits.
            [n] => match n.trim_matches([' ', '\t']).parse::<i64>() {
                Ok(n) => Ok(Self::Status(
                    u8::try_from(n.rem_euclid(256)).expect("a number mod 256 fits in a byte"),
                )),
                Err(_) => Err(err!(Usage, "exit: {n}: numeric argument required")),
            },
            _ => Err(err!(ExitTooMany, "exit: too many arguments")),
        }
    }
}

impl Builtin {
    /// `cd` changes tarnish's own folder, reading `HOME` with `env::var_os` (FR-018,
    /// FR-019). `pwd` writes the bytes of `env::current_dir()`, and a failed write is
    /// an `AppError` (FR-020). `exit` returns `Flow::Exit`.
    pub fn run(self, last: u8) -> Result<Flow, AppError> {
        match self {
            Self::Cd(target) => {
                let dir = match target {
                    CdTarget::Home => match env::var_os("HOME") {
                        None => return Err(err!(Failed, "cd: HOME not set")),
                        // POSIX leaves an empty `HOME` to the shell, and bash, zsh and
                        // dash all stay put.
                        Some(home) if home.is_empty() => return Ok(Flow::Continue(0)),
                        Some(home) => PathBuf::from(home),
                    },
                    // An empty name goes to the OS like any other, and the OS refuses
                    // it, as POSIX's `cd` requires.
                    CdTarget::Dir(dir) => dir,
                };
                env::set_current_dir(&dir)
                    .map_err(|e| err!(Failed, "cd: {}: {}", dir.display(), reason(&e)))?;
                Ok(Flow::Continue(0))
            }
            Self::Pwd => {
                let dir = env::current_dir().map_err(|e| {
                    err!(
                        Failed,
                        "pwd: error retrieving current directory: {}",
                        reason(&e)
                    )
                })?;
                // The OS's bytes as they are: `display()` would swap a name that isn't
                // UTF-8 for replacement characters.
                let mut line = dir.into_os_string().into_vec();
                line.push(b'\n');
                io::stdout()
                    .write_all(&line)
                    .map_err(|e| err!(Failed, "pwd: write error: {}", reason(&e)))?;
                Ok(Flow::Continue(0))
            }
            Self::Exit(ExitWith::LastStatus) => Ok(Flow::Exit(last)),
            Self::Exit(ExitWith::Status(status)) => Ok(Flow::Exit(status)),
        }
    }
}
