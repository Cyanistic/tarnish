use std::str::FromStr;

use mitsein::vec1::Vec1;
use winnow::combinator::{delimited, repeat, separated};
use winnow::prelude::*;
use winnow::token::{take_till, take_while};

use crate::error::{AppError, err};

/// One line of input, split into words. Structure only: no word has a meaning yet.
#[derive(Debug)]
pub enum Line {
    /// Nothing but blanks: runs nothing, status unchanged (FR-003).
    Blank,
    /// The command, then its arguments (FR-004).
    Command(Vec1<String>),
}

/// The only way in. Fails with `Usage` (2) when the grammar rejects the line.
impl FromStr for Line {
    type Err = AppError;

    fn from_str(text: &str) -> Result<Self, AppError> {
        let words = words
            .parse(text)
            .map_err(|e| err!(Usage, "syntax error at column {}", e.offset() + 1))?;
        Ok(match Vec1::try_from(words) {
            Ok(words) => Self::Command(words),
            Err(_) => Self::Blank,
        })
    }
}

// The grammar: one private parser per rule, each `fn(&mut &str) -> ModalResult<T>`.

/// Words separated by blanks (FR-004).
fn words(input: &mut &str) -> ModalResult<Vec<String>> {
    delimited(blanks, separated(0.., word, blanks1), blanks).parse_next(input)
}

/// Pieces with no blank between them, joined into one word.
fn word(input: &mut &str) -> ModalResult<String> {
    repeat(1.., bare).parse_next(input)
}

/// Plain text up to a blank. `|`, `$` and the rest are text (FR-009).
fn bare(input: &mut &str) -> ModalResult<String> {
    take_till(1.., [' ', '\t'])
        .map(String::from)
        .parse_next(input)
}

fn blanks<'s>(input: &mut &'s str) -> ModalResult<&'s str> {
    take_while(0.., [' ', '\t']).parse_next(input)
}

fn blanks1<'s>(input: &mut &'s str) -> ModalResult<&'s str> {
    take_while(1.., [' ', '\t']).parse_next(input)
}
