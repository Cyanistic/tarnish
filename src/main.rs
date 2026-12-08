//! tarnish: a small interactive shell.

mod builtin;
mod command;
mod error;
mod input;
mod line;
mod program;

use std::io::{self, Write};
use std::process::ExitCode;

use crate::command::{Command, Flow};
use crate::error::AppError;
use crate::input::{Input, Next};
use crate::line::Line;

/// Owns the input and the last status, the only state tarnish keeps. Returning
/// from here is the one way tarnish ends.
fn main() -> ExitCode {
    let mut input = match Input::open() {
        Ok(input) => input,
        Err(e) => {
            report(&e);
            return ExitCode::from(e.code().status());
        }
    };
    let mut last: u8 = 0;
    loop {
        let outcome = match input.read(last) {
            Ok(Next::Line(text)) => run_line(&text, last),
            Ok(Next::End) => break,
            Err(e) => Err(e),
        };
        last = match outcome {
            Ok(Flow::Continue(status)) => status,
            Ok(Flow::Exit(status)) => return ExitCode::from(status),
            Err(e) => {
                report(&e);
                if input.ends_at(e.code()) {
                    return ExitCode::from(e.code().status());
                }
                e.code().status()
            }
        };
    }
    ExitCode::from(last)
}

/// Split, give meaning, run. Every `?` here lands in `main`'s one `report`.
fn run_line(text: &str, last: u8) -> Result<Flow, AppError> {
    match text.parse()? {
        Line::Blank => Ok(Flow::Continue(last)),
        Line::Command(words) => Command::resolve(words)?.run(last),
    }
}

/// Prints `tarnish: {e}` on stderr. A failed write is skipped, so tarnish keeps going.
#[expect(
    clippy::disallowed_methods,
    reason = "the one place errors are printed"
)]
fn report(e: &AppError) {
    writeln!(io::stderr(), "tarnish: {e}").ok();
}
