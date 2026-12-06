use std::env;
use std::fs::File;
use std::io::{self, PipeWriter, Write};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::PathBuf;
use std::process::{self, Child, Stdio};

use mitsein::vec1::Vec1;
use nix::unistd::{AccessFlags, access};

use crate::error::{AppError, err, reason};

/// What a list of words means: a builtin, or a program that was found.
#[derive(Debug)]
pub enum Command {
    Builtin(Builtin),
    Program(Program),
}

#[derive(Debug)]
pub enum Builtin {
    Cd(CdTarget),
    Pwd,
    Exit(ExitWith),
}

#[derive(Debug)]
pub enum CdTarget {
    Home,
    Dir(PathBuf),
}

#[derive(Debug)]
pub enum ExitWith {
    LastStatus,
    Status(u8),
}

/// A program that exists and can be started. Only `Command::resolve` builds one.
#[derive(Debug)]
pub struct Program {
    /// Always contains a `/`, so std runs this file instead of searching `PATH` again.
    path: PathBuf,
    /// As typed: `argv[0]` is the command the user wrote.
    argv: Vec1<String>,
}

/// What the main loop does next.
#[derive(Debug)]
pub enum Flow {
    Continue(u8),
    Exit(u8),
}

/// Where a command's output goes.
#[derive(Debug)]
pub enum Output {
    /// tarnish's own stdout.
    Inherited,
    /// The next stage of a pipeline.
    Pipe(PipeWriter),
    /// `> file`
    File(File),
}

/// A command that has started. A builtin is already done; a program may still be running.
#[derive(Debug)]
pub enum Started {
    Done(Flow),
    Running(Running),
}

/// A program that was started and hasn't been waited for.
#[derive(Debug)]
pub struct Running {
    /// For the error message if waiting fails.
    name: String,
    child: Child,
}

impl Command {
    /// Gives the words a meaning. Reads the filesystem; changes nothing.
    pub fn resolve(argv: Vec1<String>) -> Result<Self, AppError> {
        let (name, args) = argv.split_first();
        let builtin = match name.as_str() {
            "cd" => Builtin::Cd(CdTarget::try_from(args)?),
            "pwd" if args.is_empty() => Builtin::Pwd,
            "pwd" => return Err(err!(Failed, "pwd: too many arguments")),
            "exit" => Builtin::Exit(ExitWith::try_from(args)?),
            _ => return Program::find(argv).map(Self::Program),
        };
        Ok(Self::Builtin(builtin))
    }

    /// The only step with side effects. A builtin runs to the end here,
    /// inside tarnish; a program is started and left running.
    pub fn start(self, last: u8, stdin: Stdio, stdout: Output) -> Result<Started, AppError> {
        match self {
            Self::Builtin(builtin) => builtin.run(last, stdout).map(Started::Done),
            Self::Program(program) => program.start(stdin, stdout).map(Started::Running),
        }
    }
}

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

impl TryFrom<&[String]> for ExitWith {
    type Error = AppError;

    fn try_from(args: &[String]) -> Result<Self, AppError> {
        match args {
            [] => Ok(Self::LastStatus),
            [n] => match n.parse::<i64>() {
                // The OS keeps the low 8 bits: 300 is 44, -1 is 255.
                Ok(n) => Ok(Self::Status(n.rem_euclid(256) as u8)),
                Err(_) => Err(err!(Usage, "exit: {n}: numeric argument required")),
            },
            _ => Err(err!(Usage, "exit: too many arguments")),
        }
    }
}

impl Builtin {
    fn run(self, last: u8, mut stdout: Output) -> Result<Flow, AppError> {
        match self {
            Self::Cd(target) => {
                let dir = match target {
                    CdTarget::Home => env::var_os("HOME")
                        .map(PathBuf::from)
                        .ok_or_else(|| err!(Failed, "cd: HOME not set"))?,
                    CdTarget::Dir(dir) => dir,
                };
                env::set_current_dir(&dir)
                    .map_err(|e| err!(Failed, "cd: {}: {}", dir.display(), reason(&e)))?;
            }
            Self::Pwd => {
                let dir = env::current_dir().map_err(|e| err!(Failed, "pwd: {}", reason(&e)))?;
                writeln!(stdout, "{}", dir.display())
                    .map_err(|e| err!(Failed, "pwd: write error: {}", reason(&e)))?;
            }
            Self::Exit(ExitWith::LastStatus) => return Ok(Flow::Exit(last)),
            Self::Exit(ExitWith::Status(n)) => return Ok(Flow::Exit(n)),
        }
        Ok(Flow::Continue(0))
    }
}

impl Program {
    fn find(argv: Vec1<String>) -> Result<Self, AppError> {
        let name = argv.first();
        let path = if name.contains('/') { Self::at(name)? } else { Self::on_path(name)? };
        Ok(Self { path, argv })
    }

    /// A name with a `/` is a path: no `PATH` search.
    fn at(name: &str) -> Result<PathBuf, AppError> {
        let path = PathBuf::from(name);
        match path.metadata() {
            Ok(meta) if meta.is_dir() => Err(err!(CannotRun, "{name}: is a directory")),
            Ok(_) => Ok(path),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Err(err!(NotFound, "{name}: {}", reason(&e))),
            Err(e) => Err(err!(CannotRun, "{name}: {}", reason(&e))),
        }
    }

    /// The first file on `PATH` this user may run. A match they can't run is
    /// skipped, and named in the error if nothing later can be run (FR-014, U-1).
    fn on_path(name: &str) -> Result<PathBuf, AppError> {
        let dirs = env::var_os("PATH").unwrap_or_default();
        let mut denied = None;
        for dir in env::split_paths(&dirs) {
            // An empty entry means the current folder; `./` keeps the `/` that `Program::path` needs.
            let path = if dir.as_os_str().is_empty() { PathBuf::from(".") } else { dir }.join(name);
            if !path.is_file() {
                continue;
            }
            if access(&path, AccessFlags::X_OK).is_ok() {
                return Ok(path);
            }
            denied.get_or_insert(path);
        }
        match denied {
            Some(path) => Err(err!(CannotRun, "{}: Permission denied", path.display())),
            None => Err(err!(NotFound, "{name}: command not found")),
        }
    }

    fn start(self, stdin: Stdio, stdout: Output) -> Result<Running, AppError> {
        let (name, args) = self.argv.split_first();
        let mut command = process::Command::new(&self.path);
        command.arg0(name).args(args).stdin(stdin).stdout(stdout);
        if let Ok(dir) = env::current_dir() {
            command.env("PWD", dir);
        }
        // `command` holds tarnish's copy of the pipe ends; it drops here, after the
        // spawn, so the next stage sees the end of input when this program exits.
        let child = command.spawn().map_err(|e| err!(CannotRun, "{name}: {}", reason(&e)))?;
        Ok(Running { name: name.clone(), child })
    }
}

impl Started {
    /// Waits for a running program. A builtin is already done.
    pub fn wait(self) -> Result<Flow, AppError> {
        match self {
            Self::Done(flow) => Ok(flow),
            Self::Running(running) => running.wait().map(Flow::Continue),
        }
    }
}

impl Running {
    fn wait(mut self) -> Result<u8, AppError> {
        let status = self
            .child
            .wait()
            .map_err(|e| err!(Failed, "{}: waiting: {}", self.name, reason(&e)))?;
        Ok(match (status.code(), status.signal()) {
            (Some(code), _) => code as u8,
            (None, Some(signal)) => 128 + signal as u8,
            (None, None) => 1,
        })
    }
}

impl From<Output> for Stdio {
    fn from(output: Output) -> Self {
        match output {
            Output::Inherited => Self::inherit(),
            Output::Pipe(pipe) => pipe.into(),
            Output::File(file) => file.into(),
        }
    }
}

/// So a builtin writes the same way wherever its output goes.
impl Write for Output {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Self::Inherited => io::stdout().write(buf),
            Self::Pipe(pipe) => pipe.write(buf),
            Self::File(file) => file.write(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Self::Inherited => io::stdout().flush(),
            Self::Pipe(pipe) => pipe.flush(),
            Self::File(file) => file.flush(),
        }
    }
}
