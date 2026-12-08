use std::env;
use std::io::{self, ErrorKind};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::PathBuf;
use std::process;

use mitsein::vec1::Vec1;
use nix::errno::Errno;
use nix::unistd::{AccessFlags, access};

use crate::error::{AppError, err, reason};

/// Searched when `PATH` is unset, as bash, zsh and dash do.
const DEFAULT_PATH: &str = "/usr/bin:/bin";

/// A program that exists and that this user may run. Only `Program::find` builds
/// one, so `run` never meets a name it has to look up.
#[derive(Debug)]
pub struct Program {
    /// Always contains a `/`, so std runs this file instead of searching `PATH` again.
    path: PathBuf,
    /// As typed: `argv[0]` is the command the user wrote.
    argv: Vec1<String>,
}

impl Program {
    /// A name with a `/` is a path; any other name is searched on `PATH`.
    pub fn find(argv: Vec1<String>) -> Result<Self, AppError> {
        let name = argv.first();
        let path = if name.contains('/') {
            Self::at(name)?
        } else {
            Self::on_path(name)?
        };
        Ok(Self { path, argv })
    }

    /// Runs the program and waits. The status is its exit code, or 128 plus the
    /// signal that ended it.
    pub fn run(self) -> Result<u8, AppError> {
        let status = self
            .spawn()
            .and_then(|mut child| child.wait())
            .map_err(|e| err!(CannotRun, "{}: {}", self.path.display(), reason(&e)))?;
        let status = status.code().unwrap_or_else(|| {
            128 + status
                .signal()
                .expect("a program that didn't exit was ended by a signal")
        });
        Ok(u8::try_from(status).expect("an exit code, or 128 plus a signal, fits in a byte"))
    }

    /// Starts the program without waiting for it.
    fn spawn(&self) -> io::Result<process::Child> {
        let (name, args) = self.argv.split_first();
        let mut program = process::Command::new(&self.path);
        match with_pwd(program.arg0(name).args(args)).spawn() {
            // A script without `#!` runs with `sh`, as POSIX asks. macOS's C library
            // does this on its own; Linux's doesn't. `--` keeps a path that starts
            // with `-` from reading as an option.
            Err(e) if e.raw_os_error().map(Errno::from_raw) == Some(Errno::ENOEXEC) => {
                let mut sh = process::Command::new("/bin/sh");
                with_pwd(sh.arg("--").arg(&self.path).args(args)).spawn()
            }
            started => started,
        }
    }

    /// The path as typed, if this user may run it.
    fn at(name: &str) -> Result<PathBuf, AppError> {
        let path = PathBuf::from(name);
        match path.metadata() {
            Ok(meta) if meta.is_dir() => Err(err!(CannotRun, "{name}: is a directory")),
            Ok(_) => match access(&path, AccessFlags::X_OK) {
                Ok(()) => Ok(path),
                Err(errno) => Err(err!(CannotRun, "{name}: {}", errno.desc())),
            },
            // A path through a file, like `/etc/hosts/x`, doesn't exist either.
            Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
                Err(err!(NotFound, "{name}: {}", reason(&e)))
            }
            Err(e) => Err(err!(CannotRun, "{name}: {}", reason(&e))),
        }
    }

    /// The first file on `PATH` this user may run. A match they can't run is
    /// skipped, and reported only if nothing later can run.
    fn on_path(name: &str) -> Result<PathBuf, AppError> {
        let dirs = env::var_os("PATH").unwrap_or_else(|| DEFAULT_PATH.into());
        let mut denied: Option<AppError> = None;
        for dir in env::split_paths(&dirs) {
            // An empty entry means the current folder.
            let dir = if dir.as_os_str().is_empty() {
                PathBuf::from(".")
            } else {
                dir
            };
            let path = dir.join(name);
            if !path.is_file() {
                continue;
            }
            match access(&path, AccessFlags::X_OK) {
                Ok(()) => return Ok(path),
                Err(errno) => {
                    denied.get_or_insert_with(|| {
                        err!(CannotRun, "{}: {}", path.display(), errno.desc())
                    });
                }
            }
        }
        Err(denied.unwrap_or_else(|| err!(NotFound, "{name}: command not found")))
    }
}

/// `command` with `PWD` set to the current folder.
fn with_pwd(command: &mut process::Command) -> &mut process::Command {
    match env::current_dir() {
        Ok(dir) => command.env("PWD", dir),
        // The folder is gone, and the `PWD` tarnish inherited names some other one.
        Err(_) => command.env_remove("PWD"),
    }
}
