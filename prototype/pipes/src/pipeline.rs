use std::fs::File;
use std::io;
use std::process::Stdio;

use mitsein::vec1::Vec1;

use crate::command::{Command, Flow, Output, Started};
use crate::error::{AppError, err, reason, report};
use crate::line::Stage;

/// Starts every stage, each reading what the one before it wrote, then waits
/// for all of them. Like bash, a stage that fails doesn't stop the others, and
/// the result is the last stage's.
pub fn run(stages: Vec1<Stage>, last: u8) -> Result<Flow, AppError> {
    let alone = stages.len().get() == 1;
    let mut stages = stages.into_iter().peekable();
    let mut stdin = Stdio::inherit();
    let mut started = Vec::new();
    while let Some(stage) = stages.next() {
        let (stdout, next_stdin) = match stages.peek() {
            Some(_) => {
                let (reader, writer) = io::pipe().map_err(|e| err!(Failed, "pipe: {}", reason(&e)))?;
                (Output::Pipe(writer), Stdio::from(reader))
            }
            None => (Output::Inherited, Stdio::null()), // nothing reads after the last stage
        };
        started.push(start(stage, last, stdin, stdout));
        stdin = next_stdin;
    }

    // Wait for every stage. Each error but the last is printed here; the last
    // stage's result is the pipeline's.
    let mut result = Ok(Flow::Continue(0));
    for stage in started {
        if let Err(e) = result {
            report(&e);
        }
        result = stage.and_then(Started::wait);
    }
    match result {
        // `exit` ends tarnish only on its own. In a pipeline it's a stage's status.
        Ok(Flow::Exit(status)) if !alone => Ok(Flow::Continue(status)),
        result => result,
    }
}

/// Opens the stage's files, gives its words a meaning and starts it.
fn start(stage: Stage, last: u8, stdin: Stdio, stdout: Output) -> Result<Started, AppError> {
    let stdout = stage.stdout_to.into_iter().try_fold(stdout, |_, path| {
        File::create(&path)
            .map(Output::File)
            .map_err(|e| err!(Failed, "{}: {}", path.display(), reason(&e)))
    })?;
    // `> file` alone creates the file and runs nothing.
    let Ok(words) = Vec1::try_from(stage.words) else {
        return Ok(Started::Done(Flow::Continue(0)));
    };
    Command::resolve(words)?.start(last, stdin, stdout)
}
