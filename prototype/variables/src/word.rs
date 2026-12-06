use std::env;

use mitsein::EmptyError;
use mitsein::vec1::Vec1;

/// One word as typed, before expansion. Never empty: even `""` is a piece.
#[derive(Debug)]
pub struct Word(Vec1<Piece>);

impl TryFrom<Vec<Piece>> for Word {
    type Error = EmptyError<Vec<Piece>>;

    fn try_from(pieces: Vec<Piece>) -> Result<Self, Self::Error> {
        Vec1::try_from(pieces).map(Self)
    }
}

/// A stretch of a word with no blank in it.
#[derive(Debug, Clone)]
pub enum Piece {
    /// Taken as written, quotes and backslashes already applied: `a`, `'a b'`, `\$`.
    Text(String),
    /// `$NAME` or `$?` outside double quotes: the value splits into words at blanks.
    Param(Param),
    /// `"..."`: everything inside stays one word, even when it's empty.
    DoubleQuoted(Vec<Quoted>),
}

/// A stretch inside `"..."`.
#[derive(Debug, Clone)]
pub enum Quoted {
    Text(String),
    Param(Param),
}

/// A value that is only known when the line runs.
#[derive(Debug, Clone)]
pub enum Param {
    /// `$NAME`. Unset reads as empty.
    Var(String),
    /// `$?`
    LastStatus,
}

impl Word {
    /// Fills in parameters and splits the unquoted ones, so one word
    /// becomes zero or more arguments: `$EMPTY` is none, `"$EMPTY"` is one.
    pub fn expand(self, last: u8) -> Vec<String> {
        let mut fields = Fields::default();
        for piece in self.0 {
            match piece {
                Piece::Text(text) => fields.push_str(&text),
                Piece::Param(param) => fields.push_split(&param.value(last)),
                Piece::DoubleQuoted(inside) => {
                    fields.push_str("");
                    for quoted in inside {
                        match quoted {
                            Quoted::Text(text) => fields.push_str(&text),
                            Quoted::Param(param) => fields.push_str(&param.value(last)),
                        }
                    }
                }
            }
        }
        fields.finish()
    }
}

impl Param {
    fn value(&self, last: u8) -> String {
        match self {
            Self::Var(name) => env::var(name).unwrap_or_default(),
            Self::LastStatus => last.to_string(),
        }
    }
}

/// The arguments one word is turning into.
#[derive(Default)]
struct Fields {
    done: Vec<String>,
    /// The argument being built. `Some("")` after `""`, which is still an argument.
    current: Option<String>,
}

impl Fields {
    fn push_str(&mut self, text: &str) {
        self.current.get_or_insert_default().push_str(text);
    }

    /// bash's default `IFS`: space, tab and newline end an argument.
    fn push_split(&mut self, value: &str) {
        for c in value.chars() {
            if matches!(c, ' ' | '\t' | '\n') {
                self.done.extend(self.current.take());
            } else {
                self.current.get_or_insert_default().push(c);
            }
        }
    }

    fn finish(mut self) -> Vec<String> {
        self.done.extend(self.current);
        self.done
    }
}
