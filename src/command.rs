use mitsein::vec1::Vec1;

use crate::builtin::{Builtin, CdTarget, ExitWith, operands};
use crate::error::{AppError, err};
use crate::program::Program;

/// What a line's words mean: a builtin, or a program that was found.
#[derive(Debug)]
pub enum Command {
    Builtin(Builtin),
    Program(Program),
}

/// What the main loop does next. The number is the new last status.
#[derive(Debug)]
pub enum Flow {
    Continue(u8),
    Exit(u8),
}

impl Command {
    /// Gives the words a meaning, like `File::open` builds a `File`. `cd`, `pwd` and
    /// `exit` win over `PATH` (FR-012), and their arguments are matched as slice
    /// patterns, the same way `CdTarget` and `ExitWith` match theirs; `cd` and `pwd`
    /// see theirs through `operands`. Any other name is `Program::find`. Reads the
    /// filesystem; changes nothing.
    pub fn resolve(words: Vec1<String>) -> Result<Self, AppError> {
        let (name, args) = words.split_first();
        let builtin = match (name.as_str(), args) {
            ("cd", args) => Builtin::Cd(CdTarget::try_from(operands(args))?),
            ("pwd", args) if operands(args).is_empty() => Builtin::Pwd,
            ("pwd", _) => return Err(err!(Failed, "pwd: too many arguments")),
            ("exit", args) => Builtin::Exit(ExitWith::try_from(args)?),
            _ => return Program::find(words).map(Self::Program),
        };
        Ok(Self::Builtin(builtin))
    }

    /// The only step with side effects.
    pub fn run(self, last: u8) -> Result<Flow, AppError> {
        match self {
            Self::Builtin(builtin) => builtin.run(last),
            Self::Program(program) => program.run().map(Flow::Continue),
        }
    }
}
