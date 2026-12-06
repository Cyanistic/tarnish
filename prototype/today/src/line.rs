use std::str::FromStr;

use mitsein::vec1::Vec1;
use winnow::combinator::{alt, cut_err, delimited, opt, preceded, repeat, separated};
use winnow::error::{ContextError, StrContext};
use winnow::prelude::*;
use winnow::token::{any, one_of, take_till, take_while};

use crate::error::{AppError, err};

/// One line of input, split into words. Structure only: no word has a meaning yet.
#[derive(Debug)]
pub enum Line {
    Blank,
    Command(Vec1<String>),
}

impl FromStr for Line {
    type Err = AppError;

    fn from_str(text: &str) -> Result<Self, AppError> {
        let words = words.parse(text).map_err(|e| match e.inner().context().next() {
            Some(StrContext::Label(message)) => err!(Usage, "{message}"),
            _ => err!(Usage, "syntax error at column {}", e.offset() + 1),
        })?;
        Ok(match Vec1::try_from(words) {
            Ok(words) => Self::Command(words),
            Err(_) => Self::Blank,
        })
    }
}

/// Words separated by blanks. A backslash at the very end of the line is dropped (U-4).
fn words(input: &mut &str) -> ModalResult<Vec<String>> {
    delimited(blanks, separated(0.., word, blanks1), (blanks, opt('\\'))).parse_next(input)
}

/// Pieces with no blank between them, joined: `a"b c"d` is one word.
fn word(input: &mut &str) -> ModalResult<String> {
    repeat(1.., alt((single_quoted, double_quoted, escaped, bare))).parse_next(input)
}

/// `'...'`: every character inside is literal.
fn single_quoted(input: &mut &str) -> ModalResult<String> {
    delimited('\'', take_till(0.., '\''), closing('\'', "unclosed single quote"))
        .map(String::from)
        .parse_next(input)
}

/// `"..."`: literal, except that `\` before `"`, `\`, `$` or `` ` `` gives that character.
fn double_quoted(input: &mut &str) -> ModalResult<String> {
    let inside = alt((
        take_till(1.., ['"', '\\']),
        preceded('\\', one_of(['"', '\\', '$', '`']).take()),
        '\\'.take(), // before any other character, the backslash stays
    ));
    delimited('"', repeat(0.., inside), closing('"', "unclosed double quote")).parse_next(input)
}

/// `\x` outside quotes: the next character, taken literally.
fn escaped(input: &mut &str) -> ModalResult<String> {
    preceded('\\', any).map(String::from).parse_next(input)
}

/// Plain text, up to a blank, a quote or a backslash.
fn bare(input: &mut &str) -> ModalResult<String> {
    take_till(1.., [' ', '\t', '\'', '"', '\\'])
        .map(String::from)
        .parse_next(input)
}

/// The closing quote. Without it the line is an error, not a different parse.
/// The label is the message the user sees.
fn closing<'s>(quote: char, message: &'static str) -> impl ModalParser<&'s str, char, ContextError> {
    cut_err(quote).context(StrContext::Label(message))
}

fn blanks<'s>(input: &mut &'s str) -> ModalResult<&'s str> {
    take_while(0.., [' ', '\t']).parse_next(input)
}

fn blanks1<'s>(input: &mut &'s str) -> ModalResult<&'s str> {
    take_while(1.., [' ', '\t']).parse_next(input)
}
