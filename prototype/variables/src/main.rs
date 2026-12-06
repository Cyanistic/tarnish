//! PROTOTYPE, throwaway. Shape 2 revised, plus `$NAME` and `$?`. See ../../README.md.

mod command;
mod error;
mod line;
mod word;

use std::env;
use std::fmt::Debug;
use std::io::{self, IsTerminal, Lines, StdinLock, Write};
use std::process;

use mitsein::vec1::Vec1;
use rustyline::DefaultEditor;
use rustyline::error::ReadlineError;

use crate::command::{Command, Flow};
use crate::error::{AppError, err};
use crate::line::Line;

fn main() {
    // Ctrl-C guard: a handler that does nothing. tarnish survives Ctrl-C, and a
    // program it starts gets the default action, because exec resets caught signals.
    if let Err(e) = ctrlc::set_handler(|| {}) {
        report(&err!(Failed, "can't install the Ctrl-C handler: {e}"));
    }

    let mut input = Input::open();
    let mut last: u8 = 0;
    loop {
        let text = match input.read(last) {
            Ok(Read::Line(text)) => text,
            Ok(Read::Interrupted) => continue,
            Ok(Read::End) => break,
            Err(e) => {
                report(&e);
                break;
            }
        };
        match run_line(&text, last) {
            Ok(Flow::Continue(status)) => last = status,
            Ok(Flow::Exit(status)) => process::exit(status.into()),
            Err(e) => {
                report(&e);
                last = e.code().status();
            }
        }
    }
    process::exit(last.into());
}

/// Split, give meaning, run. Every `?` here lands in the main loop's one report.
fn run_line(text: &str, last: u8) -> Result<Flow, AppError> {
    let line: Line = trace("line", text.parse())?;
    let Line::Command(words) = line else {
        return Ok(Flow::Continue(last));
    };
    let words: Vec<String> = trace("expand", words.into_iter().flat_map(|word| word.expand(last)).collect());
    // `$EMPTY` alone expands to nothing: no command runs, and the status is 0, as in bash.
    let Ok(words) = Vec1::try_from(words) else {
        return Ok(Flow::Continue(0));
    };
    let command = trace("resolve", Command::resolve(words))?;
    trace("run", command.run(last))
}

#[expect(clippy::print_stderr, reason = "the one place errors are printed")]
fn report(e: &AppError) {
    eprintln!("tarnish: {e}");
}

/// PROTOTYPE ONLY: shows each step's value when a person is typing.
#[expect(clippy::print_stderr, reason = "prototype trace")]
fn trace<T: Debug>(step: &str, value: T) -> T {
    if io::stdin().is_terminal() {
        eprintln!("\x1b[2m  {step:<8} {value:?}\x1b[0m");
    }
    value
}

/// Where lines come from.
enum Input {
    Terminal(Box<DefaultEditor>),
    Pipe(Lines<StdinLock<'static>>),
}

enum Read {
    Line(String),
    Interrupted,
    End,
}

impl Input {
    fn open() -> Self {
        if io::stdin().is_terminal()
            && let Ok(editor) = DefaultEditor::new()
        {
            return Self::Terminal(Box::new(editor));
        }
        Self::Pipe(io::stdin().lines())
    }

    fn read(&mut self, last: u8) -> Result<Read, AppError> {
        match self {
            Self::Terminal(editor) => match editor.readline(&prompt(last)) {
                Ok(text) => {
                    if !text.trim().is_empty() {
                        // History lives in memory; a failed add only loses this entry.
                        editor.add_history_entry(text.as_str()).ok();
                    }
                    Ok(Read::Line(text))
                }
                Err(ReadlineError::Interrupted) => Ok(Read::Interrupted),
                Err(ReadlineError::Eof) => {
                    writeln!(io::stdout(), "exit").ok();
                    Ok(Read::End)
                }
                Err(e) => Err(err!(Failed, "reading input: {e}")),
            },
            Self::Pipe(lines) => match lines.next() {
                Some(Ok(text)) => Ok(Read::Line(text)),
                Some(Err(e)) => Err(err!(Failed, "reading input: {}", error::reason(&e))),
                None => Ok(Read::End),
            },
        }
    }
}

/// `~/src [1] $ `, built fresh from the current folder, HOME and the last status.
fn prompt(last: u8) -> String {
    let dir = env::current_dir().unwrap_or_default();
    let shown = match env::var_os("HOME") {
        Some(home) if !home.is_empty() && dir.starts_with(&home) => {
            let rest = dir.strip_prefix(&home).unwrap_or(&dir);
            if rest.as_os_str().is_empty() {
                "~".to_owned()
            } else {
                format!("~/{}", rest.display())
            }
        }
        _ => dir.display().to_string(),
    };
    match last {
        0 => format!("{shown} $ "),
        n => format!("{shown} [{n}] $ "),
    }
}
