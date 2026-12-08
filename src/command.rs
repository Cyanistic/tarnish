use mitsein::vec1::Vec1;

use crate::builtin::Builtin;
use crate::error::AppError;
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
    /// Gives the words a meaning. Reads the filesystem to find a program, but
    /// changes nothing.
    pub fn resolve(words: Vec1<String>) -> Result<Self, AppError> {
        let (name, args) = words.split_first();
        match Builtin::parse(name, args) {
            Some(builtin) => builtin.map(Self::Builtin),
            None => Program::find(words).map(Self::Program),
        }
    }

    /// The only step with side effects.
    pub fn run(self, last: u8) -> Result<Flow, AppError> {
        match self {
            Self::Builtin(builtin) => builtin.run(last),
            Self::Program(program) => program.run().map(Flow::Continue),
        }
    }
}
