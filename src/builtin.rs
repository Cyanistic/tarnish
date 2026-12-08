use std::env;
use std::io::{self, Write};
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;

use crate::command::Flow;
use crate::error::{AppError, err, reason};

/// A builtin, with its arguments already checked.
#[derive(Debug)]
pub enum Builtin {
    Cd(CdTarget),
    Pwd,
    Exit(ExitWith),
}

/// Where `cd` goes.
#[derive(Debug)]
pub enum CdTarget {
    Home,
    Dir(PathBuf),
}

/// What `exit` ends tarnish with.
#[derive(Debug)]
pub enum ExitWith {
    LastStatus,
    /// Already wrapped into 0 to 255: `300` is 44, `-1` is 255.
    Status(u8),
}

/// `cd`'s and `pwd`'s arguments without a leading `--`, which only marks the end
/// of options. POSIX doesn't give `exit` that rule, so it skips this.
fn operands(args: &[String]) -> &[String] {
    match args {
        [first, rest @ ..] if first == "--" => rest,
        _ => args,
    }
}

impl TryFrom<&[String]> for CdTarget {
    type Error = AppError;

    fn try_from(args: &[String]) -> Result<Self, AppError> {
        match operands(args) {
            [] => Ok(Self::Home),
            [dir] => Ok(Self::Dir(PathBuf::from(dir))),
            _ => Err(err!(Failed, "cd: too many arguments")),
        }
    }
}

impl TryFrom<&[String]> for ExitWith {
    type Error = AppError;

    fn try_from(args: &[String]) -> Result<Self, AppError> {
        match args {
            [] => Ok(Self::LastStatus),
            // Like bash: blanks around the number, a sign, anything that fits in 64 bits.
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
    /// `None` when `name` isn't a builtin; otherwise the builtin, or why its
    /// arguments are wrong.
    pub fn parse(name: &str, args: &[String]) -> Option<Result<Self, AppError>> {
        let builtin = match name {
            "cd" => CdTarget::try_from(args).map(Self::Cd),
            "pwd" => match operands(args) {
                [] => Ok(Self::Pwd),
                _ => Err(err!(Failed, "pwd: too many arguments")),
            },
            "exit" => ExitWith::try_from(args).map(Self::Exit),
            _ => return None,
        };
        Some(builtin)
    }

    /// Runs the builtin in tarnish's own process.
    pub fn run(self, last: u8) -> Result<Flow, AppError> {
        match self {
            Self::Cd(target) => cd(target).map(|()| Flow::Continue(0)),
            Self::Pwd => pwd().map(|()| Flow::Continue(0)),
            Self::Exit(ExitWith::LastStatus) => Ok(Flow::Exit(last)),
            Self::Exit(ExitWith::Status(status)) => Ok(Flow::Exit(status)),
        }
    }
}

fn cd(target: CdTarget) -> Result<(), AppError> {
    let dir = match target {
        CdTarget::Home => match env::var_os("HOME") {
            None => return Err(err!(Failed, "cd: HOME not set")),
            // An empty `HOME` stays put, as in bash.
            Some(home) if home.is_empty() => return Ok(()),
            Some(home) => PathBuf::from(home),
        },
        CdTarget::Dir(dir) => dir,
    };
    env::set_current_dir(&dir).map_err(|e| err!(Failed, "cd: {}: {}", dir.display(), reason(&e)))
}

fn pwd() -> Result<(), AppError> {
    let dir = env::current_dir().map_err(|e| {
        err!(
            Failed,
            "pwd: error retrieving current directory: {}",
            reason(&e)
        )
    })?;
    // The OS's bytes as they are, since `display()` would mangle a name that isn't UTF-8.
    let mut line = dir.into_os_string().into_vec();
    line.push(b'\n');
    io::stdout()
        .write_all(&line)
        .map_err(|e| err!(Failed, "pwd: write error: {}", reason(&e)))
}
