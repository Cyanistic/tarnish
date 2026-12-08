use std::env;
use std::io::{self, ErrorKind};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::PathBuf;
use std::process;

use mitsein::vec1::Vec1;
use nix::errno::Errno;
use nix::unistd::{AccessFlags, access};

use crate::error::{AppError, err, reason};

/// Where to search when `PATH` is unset: the folders bash, zsh and dash all
/// search then (D-2).
const DEFAULT_PATH: &str = "/usr/bin:/bin";

/// A program that exists and that this user may run. Only `Program::find` builds
/// one, so `run` never meets a name it has to look up.
#[derive(Debug)]
pub struct Program {
    /// Always contains a `/`, so std runs this file instead of searching `PATH` again.
    path: PathBuf,
    /// As typed: `argv[0]` is the command the user wrote (FR-015).
    argv: Vec1<String>,
}

impl Program {
    /// A name with a `/` is a path (FR-013); any other name is searched on `PATH` (FR-014).
    pub fn find(argv: Vec1<String>) -> Result<Self, AppError> {
        let name = argv.first();
        let path = if name.contains('/') {
            Self::at(name)?
        } else {
            Self::on_path(name)?
        };
        Ok(Self { path, argv })
    }

    /// Starts the program with tarnish's stdin, stdout, stderr and environment, plus
    /// `PWD` from the current folder (FR-018), and waits. The status is the exit code,
    /// or 128 plus the signal that ended it (FR-016).
    pub fn run(self) -> Result<u8, AppError> {
        let (name, args) = self.argv.split_first();
        let mut program = process::Command::new(&self.path);
        program.arg0(name).args(args);
        let status = match start_and_wait(&mut program) {
            // A file the OS doesn't know how to start, like a script without `#!`, runs
            // with `sh` (POSIX 2.9.1.6, FR-032). macOS's C library does this on its own,
            // and Linux's doesn't. `--` keeps a path that starts with `-` from being
            // read as one of `sh`'s options.
            Err(e) if e.raw_os_error().map(Errno::from_raw) == Some(Errno::ENOEXEC) => {
                let mut sh = process::Command::new("/bin/sh");
                start_and_wait(sh.arg("--").arg(&self.path).args(args))
            }
            started => started,
        }
        .map_err(|e| err!(CannotRun, "{}: {}", self.path.display(), reason(&e)))?;
        let status = match status.code() {
            Some(code) => code,
            None => {
                128 + status
                    .signal()
                    .expect("a program that didn't exit was ended by a signal")
            }
        };
        Ok(u8::try_from(status).expect("an exit code, or 128 plus a signal, fits in a byte"))
    }

    /// The path as typed: 127 when it doesn't exist, 126 for a directory, a file this
    /// user may not run, or any other reason it can't be reached (FR-017).
    fn at(name: &str) -> Result<PathBuf, AppError> {
        let path = PathBuf::from(name);
        match path.metadata() {
            Ok(meta) if meta.is_dir() => Err(err!(CannotRun, "{name}: is a directory")),
            Ok(_) => match access(&path, AccessFlags::X_OK) {
                Ok(()) => Ok(path),
                Err(errno) => Err(err!(CannotRun, "{name}: {}", errno.desc())),
            },
            // A path through a file, like `/etc/hosts/x`, doesn't exist either. POSIX
            // gives it 127, as zsh and dash do, where bash gives 126.
            Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
                Err(err!(NotFound, "{name}: {}", reason(&e)))
            }
            Err(e) => Err(err!(CannotRun, "{name}: {}", reason(&e))),
        }
    }

    /// The first file on `PATH` this user may run, asked with `access` (decision 10).
    /// An empty entry means the current folder, written `./`; an unset `PATH` searches
    /// `/usr/bin:/bin` (D-2). A match the user can't run is skipped, and named with its
    /// full path and 126 if nothing later can run (FR-014, U-1).
    fn on_path(name: &str) -> Result<PathBuf, AppError> {
        let dirs = env::var_os("PATH").unwrap_or_else(|| DEFAULT_PATH.into());
        // The error to report if nothing later on `PATH` can run (U-1).
        let mut denied: Option<AppError> = None;
        for dir in env::split_paths(&dirs) {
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

/// Starts `command` with `PWD` set to the current folder (FR-018), and waits for it.
fn start_and_wait(command: &mut process::Command) -> io::Result<process::ExitStatus> {
    match env::current_dir() {
        Ok(dir) => command.env("PWD", dir),
        // The folder is gone, so there is no path to give, and the PWD tarnish
        // inherited would name some other folder.
        Err(_) => command.env_remove("PWD"),
    };
    command.status()
}
