use std::str::FromStr;

use mitsein::vec1::Vec1;
use winnow::combinator::{alt, cut_err, delimited, opt, preceded, repeat, separated};
use winnow::error::{ContextError, StrContext};
use winnow::prelude::*;
use winnow::token::{any, one_of, take_till, take_while};

use crate::error::{AppError, err};
use crate::word::{Param, Piece, Quoted, Word};

/// One line of input, split into words. Structure only: no word has a meaning yet.
#[derive(Debug)]
pub enum Line {
    Blank,
    Command(Vec1<Word>),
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
fn words(input: &mut &str) -> ModalResult<Vec<Word>> {
    delimited(blanks, separated(0.., word, blanks1), (blanks, opt('\\'))).parse_next(input)
}

/// Pieces with no blank between them: `a"$X"b` is one word.
fn word(input: &mut &str) -> ModalResult<Word> {
    let piece = alt((
        single_quoted,
        double_quoted,
        escaped,
        param.map(Piece::Param),
        bare,
        '$'.map(|_| Piece::Text("$".to_owned())), // a `$` before anything else is text
    ));
    repeat(1.., piece).try_map(|pieces: Vec<Piece>| Word::try_from(pieces)).parse_next(input)
}

/// `'...'`: every character inside is literal.
fn single_quoted(input: &mut &str) -> ModalResult<Piece> {
    delimited('\'', take_till(0.., '\''), closing('\'', "unclosed single quote"))
        .map(|text: &str| Piece::Text(text.to_owned()))
        .parse_next(input)
}

/// `"..."`: literal, except for parameters, and `\` before `"`, `\`, `$` or `` ` ``.
fn double_quoted(input: &mut &str) -> ModalResult<Piece> {
    let inside = alt((
        param.map(Quoted::Param),
        take_till(1.., ['"', '\\', '$']).map(|text: &str| Quoted::Text(text.to_owned())),
        preceded('\\', one_of(['"', '\\', '$', '`'])).map(|c: char| Quoted::Text(c.to_string())),
        one_of(['\\', '$']).map(|c: char| Quoted::Text(c.to_string())), // otherwise they stay
    ));
    delimited('"', repeat(0.., inside), closing('"', "unclosed double quote"))
        .map(Piece::DoubleQuoted)
        .parse_next(input)
}

/// `$NAME` or `$?`.
fn param(input: &mut &str) -> ModalResult<Param> {
    let name = (
        one_of(|c: char| c.is_ascii_alphabetic() || c == '_'),
        take_while(0.., |c: char| c.is_ascii_alphanumeric() || c == '_'),
    );
    preceded('$', alt(('?'.map(|_| Param::LastStatus), name.take().map(|name: &str| Param::Var(name.to_owned())))))
        .parse_next(input)
}

/// `\x` outside quotes: the next character, taken literally.
fn escaped(input: &mut &str) -> ModalResult<Piece> {
    preceded('\\', any).map(|c: char| Piece::Text(c.to_string())).parse_next(input)
}

/// Plain text, up to a blank, a quote, a backslash or a `$`.
fn bare(input: &mut &str) -> ModalResult<Piece> {
    take_till(1.., [' ', '\t', '\'', '"', '\\', '$'])
        .map(|text: &str| Piece::Text(text.to_owned()))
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
