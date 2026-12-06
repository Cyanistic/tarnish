use std::path::PathBuf;
use std::str::FromStr;

use mitsein::vec1::Vec1;
use winnow::combinator::{alt, cut_err, delimited, opt, preceded, repeat, separated, terminated};
use winnow::error::{ContextError, StrContext};
use winnow::prelude::*;
use winnow::token::{any, one_of, take_till, take_while};

use crate::error::{AppError, err};

/// One line of input: commands joined by `|`. Structure only: no word has a meaning yet.
#[derive(Debug)]
pub enum Line {
    Blank,
    Pipeline(Vec1<Stage>),
}

/// One command in a pipeline, and where its output goes.
#[derive(Debug, Default)]
pub struct Stage {
    /// The command and its arguments, redirects taken out. Empty for `> file`
    /// alone, which only creates the file, as in bash.
    pub words: Vec<String>,
    /// Each `> file`, in order. Every one is created; output goes to the last.
    pub stdout_to: Vec<PathBuf>,
}

/// A word or a redirect: what a stage is made of.
enum Item {
    Word(String),
    StdoutTo(PathBuf),
}

impl FromStr for Line {
    type Err = AppError;

    fn from_str(text: &str) -> Result<Self, AppError> {
        let stages = line.parse(text).map_err(|e| match e.inner().context().next() {
            Some(StrContext::Label(message)) => err!(Usage, "{message}"),
            _ => match text[e.offset()..].chars().next() {
                Some(c) => err!(Usage, "syntax error near unexpected token `{c}'"),
                None => err!(Usage, "syntax error"),
            },
        })?;
        Ok(match Vec1::try_from(stages) {
            Ok(stages) => Self::Pipeline(stages),
            Err(_) => Self::Blank,
        })
    }
}

/// Stages joined by `|`. A backslash at the very end of the line is dropped (U-4).
fn line(input: &mut &str) -> ModalResult<Vec<Stage>> {
    delimited(blanks, separated(0.., stage, terminated('|', blanks)), opt('\\')).parse_next(input)
}

/// Words and redirects in any order: `echo a > out b` runs `echo a b`.
fn stage(input: &mut &str) -> ModalResult<Stage> {
    repeat(1.., terminated(item, blanks))
        .fold(Stage::default, |mut stage, item| {
            match item {
                Item::Word(word) => stage.words.push(word),
                Item::StdoutTo(path) => stage.stdout_to.push(path),
            }
            stage
        })
        .parse_next(input)
}

fn item(input: &mut &str) -> ModalResult<Item> {
    alt((stdout_to.map(Item::StdoutTo), word.map(Item::Word))).parse_next(input)
}

/// `> file`
fn stdout_to(input: &mut &str) -> ModalResult<PathBuf> {
    preceded(('>', blanks), cut_err(word).context(StrContext::Label("missing file name after >")))
        .map(PathBuf::from)
        .parse_next(input)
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

/// Plain text, up to a blank, a quote, a backslash, `|` or `>`.
fn bare(input: &mut &str) -> ModalResult<String> {
    take_till(1.., [' ', '\t', '\'', '"', '\\', '|', '>'])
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
