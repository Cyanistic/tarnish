use mitsein::vec1::Vec1;

use crate::error::AppError;
use crate::program::Program;

/// What a line's words mean: a program that was found.
#[derive(Debug)]
pub enum Command {
    Program(Program),
}

/// What the main loop does next. The number is the new last status.
#[derive(Debug)]
pub enum Flow {
    Continue(u8),
}

impl Command {
    /// Gives the words a meaning, like `File::open` builds a `File`: the program
    /// `Program::find` finds for them. Reads the filesystem; changes nothing.
    pub fn resolve(words: Vec1<String>) -> Result<Self, AppError> {
        Program::find(words).map(Self::Program)
    }

    /// The only step with side effects.
    pub fn run(self) -> Result<Flow, AppError> {
        match self {
            Self::Program(program) => program.run().map(Flow::Continue),
        }
    }
}
