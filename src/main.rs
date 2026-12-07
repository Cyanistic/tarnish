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
use crate::error::{AppError, err};
use crate::input::{Input, Next};
use crate::line::Line;

/// Owns the input and the last status, the only state tarnish keeps. Each line
/// goes through `run_line`; `Flow::Exit`, `Next::End` and an error that
/// `Input::ends_at` picks end the loop, and returning is the one way tarnish ends
/// (FR-002, FR-021). A line that isn't valid UTF-8 fails on its own (D-4).
fn main() -> ExitCode {
    let mut input = match start() {
        Ok(input) => input,
        // D-3: without its guard or its input, tarnish can't do its job.
        Err(e) => {
            report(&e);
            return ExitCode::from(e.code().status());
        }
    };
    let mut last: u8 = 0;
    loop {
        let outcome = match input.read(last) {
            Ok(Next::Line(text)) => run_line(&text, last),
            // Ctrl-C at the prompt: nothing ran, so the status stays (U-2).
            Ok(Next::Interrupted) => continue,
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

/// Installs the Ctrl-C guard, then opens the input. Either failing ends tarnish
/// with status 1 (D-3).
fn start() -> Result<Input, AppError> {
    // Ctrl-C reaches every process in the terminal's foreground group, tarnish
    // included. A handler that does nothing keeps tarnish alive, and unlike ignoring
    // the signal it isn't passed on, so the program tarnish starts still stops
    // (decision 6). rustyline swaps in its own handler while it reads a line, then
    // puts this one back.
    ctrlc::set_handler(|| {}).map_err(|e| err!(Failed, "installing the Ctrl-C guard: {e}"))?;
    Input::open()
}

/// Split, give meaning, run. Every `?` here lands in `main`'s one `report`.
fn run_line(text: &str, last: u8) -> Result<Flow, AppError> {
    let line: Line = text.parse()?;
    let Line::Command(words) = line else {
        return Ok(Flow::Continue(last));
    };
    let command = Command::resolve(words)?;
    command.run(last)
}

/// `tarnish: {e}` on stderr (FR-027). A failed write is skipped, as bash and zsh
/// skip it, so tarnish keeps going (A-3).
#[expect(
    clippy::disallowed_methods,
    reason = "the one place errors are printed"
)]
fn report(e: &AppError) {
    writeln!(io::stderr(), "tarnish: {e}").ok();
}
