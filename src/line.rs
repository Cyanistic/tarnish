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
    /// Nothing but blanks: runs nothing, status unchanged (FR-003).
    Blank,
    /// The command, then its arguments (FR-004).
    Command(Vec1<String>),
}

/// The only way in. Fails with `Usage` (2): "unclosed single quote" or
/// "unclosed double quote" (FR-010, U-5).
impl FromStr for Line {
    type Err = AppError;

    fn from_str(text: &str) -> Result<Self, AppError> {
        let words = words.parse(text).map_err(|e| {
            let message = e
                .inner()
                .context()
                .find_map(|context| match context {
                    StrContext::Label(message) => Some(*message),
                    _ => None,
                })
                // `bare` and `escaped` take any character, so the only rule that
                // can fail is `closing`, and every `closing` carries a label.
                .expect("the grammar only fails at a missing closing quote");
            err!(Usage, "{message}")
        })?;
        Ok(match Vec1::try_from(words) {
            Ok(words) => Self::Command(words),
            Err(_) => Self::Blank,
        })
    }
}

// The grammar: one private parser per rule, each `fn(&mut &str) -> ModalResult<T>`.

/// Words separated by blanks. A backslash at the very end is dropped (FR-011).
fn words(input: &mut &str) -> ModalResult<Vec<String>> {
    delimited(blanks, separated(0.., word, blanks1), (blanks, opt('\\'))).parse_next(input)
}

/// Pieces with no blank between them, joined: `a"b c"d` is one word (FR-008).
fn word(input: &mut &str) -> ModalResult<String> {
    repeat(1.., alt((single_quoted, double_quoted, escaped, bare))).parse_next(input)
}

/// `'...'`: every character inside is literal (FR-005).
fn single_quoted(input: &mut &str) -> ModalResult<String> {
    delimited(
        '\'',
        take_till(0.., '\''),
        closing('\'', "unclosed single quote"),
    )
    .map(String::from)
    .parse_next(input)
}

/// `"..."`: literal, except `\` before `"`, `\`, `$` or `` ` `` (FR-006).
fn double_quoted(input: &mut &str) -> ModalResult<String> {
    let inside = alt((
        take_till(1.., ['"', '\\']),
        preceded('\\', one_of(['"', '\\', '$', '`']).take()),
        // Before any other character, the backslash stays.
        '\\'.take(),
    ));
    delimited(
        '"',
        repeat(0.., inside),
        closing('"', "unclosed double quote"),
    )
    .parse_next(input)
}

/// `\x` outside quotes: the next character, taken literally (FR-007).
fn escaped(input: &mut &str) -> ModalResult<String> {
    preceded('\\', any).map(String::from).parse_next(input)
}

/// Plain text up to a blank, a quote or a backslash. `|`, `$` and the rest are text (FR-009).
fn bare(input: &mut &str) -> ModalResult<String> {
    take_till(1.., [' ', '\t', '\'', '"', '\\'])
        .map(String::from)
        .parse_next(input)
}

/// The closing quote, or the whole line fails with `message`, which the user sees.
fn closing<'s>(
    quote: char,
    message: &'static str,
) -> impl ModalParser<&'s str, char, ContextError> {
    cut_err(quote).context(StrContext::Label(message))
}

fn blanks<'s>(input: &mut &'s str) -> ModalResult<&'s str> {
    take_while(0.., [' ', '\t']).parse_next(input)
}

fn blanks1<'s>(input: &mut &'s str) -> ModalResult<&'s str> {
    take_while(1.., [' ', '\t']).parse_next(input)
}

#[cfg(test)]
mod tests {
    // Named tests: quoting bugs look right on screen (AGENTS.md, Tests). The table
    // pins each rule in the product paper; the property looks for combinations
    // nobody wrote down. Both go through `str::parse::<Line>`.

    use proptest::collection::vec;
    use proptest::prelude::*;

    use super::Line;

    /// A line and what it must become. `Ok(&[])` is `Line::Blank`; `Err` holds the message.
    struct Case {
        line: &'static str,
        words: Result<&'static [&'static str], &'static str>,
    }

    /// One case for each of FR-004 to FR-011 at least (SC-003).
    #[test]
    fn lines_split_into_words_as_bash_splits_them() {
        let cases = [
            // FR-003: a blank line has no words.
            Case {
                line: "",
                words: Ok(&[]),
            },
            Case {
                line: " \t ",
                words: Ok(&[]),
            },
            // FR-004: unquoted spaces and tabs separate words.
            Case {
                line: "ls -la /tmp",
                words: Ok(&["ls", "-la", "/tmp"]),
            },
            Case {
                line: "  a \t b  ",
                words: Ok(&["a", "b"]),
            },
            Case {
                line: "a\tb",
                words: Ok(&["a", "b"]),
            },
            // FR-005: everything between single quotes is literal.
            Case {
                line: "'x y'",
                words: Ok(&["x y"]),
            },
            Case {
                line: r"'single\n'",
                words: Ok(&[r"single\n"]),
            },
            Case {
                line: r#"'a"b\'"#,
                words: Ok(&[r#"a"b\"#]),
            },
            // FR-006: inside double quotes, `\` escapes only `"`, `\`, `$` and `` ` ``.
            Case {
                line: r#""q\"z" "back\\slash" "dollar\$" "tick\`""#,
                words: Ok(&[r#"q"z"#, r"back\slash", "dollar$", "tick`"]),
            },
            Case {
                line: r#""a\b""#,
                words: Ok(&[r"a\b"]),
            },
            Case {
                line: r#""it's""#,
                words: Ok(&["it's"]),
            },
            // FR-007: outside quotes, `\` takes the next character literally.
            Case {
                line: r"e\ f x\ay",
                words: Ok(&["e f", "xay"]),
            },
            Case {
                line: r#"\'\"\\"#,
                words: Ok(&[r#"'"\"#]),
            },
            // FR-008: pieces with no blank between them are one word.
            Case {
                line: r#"a"b c"d"#,
                words: Ok(&["ab cd"]),
            },
            Case {
                line: r#"'' """#,
                words: Ok(&["", ""]),
            },
            Case {
                line: r#"'it'\''s'"#,
                words: Ok(&["it's"]),
            },
            // FR-009: characters other shells give a meaning to are plain text.
            Case {
                line: "ls | wc",
                words: Ok(&["ls", "|", "wc"]),
            },
            Case {
                line: "echo $HOME ~ a&b;c <x> (y) `z` * ? [ #",
                words: Ok(&[
                    "echo", "$HOME", "~", "a&b;c", "<x>", "(y)", "`z`", "*", "?", "[", "#",
                ]),
            },
            // FR-010: a line that ends inside a quote is an error.
            Case {
                line: "echo 'abc",
                words: Err("unclosed single quote"),
            },
            Case {
                line: r#"echo "abc"#,
                words: Err("unclosed double quote"),
            },
            Case {
                line: r#"echo "abc\"#,
                words: Err("unclosed double quote"),
            },
            Case {
                line: r#"'a"b"#,
                words: Err("unclosed single quote"),
            },
            // FR-011: a backslash at the very end is dropped.
            Case {
                line: r"echo abc\",
                words: Ok(&["echo", "abc"]),
            },
            Case {
                line: r"echo \",
                words: Ok(&["echo"]),
            },
            Case {
                line: r"\",
                words: Ok(&[]),
            },
            Case {
                line: r"echo \\",
                words: Ok(&["echo", r"\"]),
            },
        ];
        for case in cases {
            let want = case
                .words
                .map(|words| words.iter().map(|word| word.to_string()).collect())
                .map_err(String::from);
            assert_eq!(parsed_words(case.line), want, "line: {:?}", case.line);
        }
    }

    /// The three ways to write a word so that every character in it is taken literally.
    #[derive(Debug, Clone, Copy)]
    enum Style {
        /// `'it'\''s'`
        Single,
        /// `"say \"hi\" \$5"`: a backslash before `"`, `\`, `$` and `` ` ``
        Double,
        /// `a\ b\|c`: a backslash before every character
        Backslash,
    }

    impl Style {
        /// `word` written in this style. An empty word is `''` in every style,
        /// since a backslash before nothing writes nothing.
        fn quote(self, word: &str) -> String {
            if word.is_empty() {
                return "''".into();
            }
            match self {
                Self::Single => format!("'{}'", word.replace('\'', r"'\''")),
                Self::Double => {
                    let mut quoted = String::from('"');
                    for c in word.chars() {
                        if matches!(c, '"' | '\\' | '$' | '`') {
                            quoted.push('\\');
                        }
                        quoted.push(c);
                    }
                    quoted.push('"');
                    quoted
                }
                Self::Backslash => word.chars().flat_map(|c| ['\\', c]).collect(),
            }
        }
    }

    /// Any text without a newline, which no line can hold. Includes `|`, `$` and
    /// the rest, so the property still holds once one of them gets a meaning.
    fn any_text() -> impl Strategy<Value = String> {
        "[^\n]*"
    }

    fn any_style() -> impl Strategy<Value = Style> {
        prop_oneof![
            Just(Style::Single),
            Just(Style::Double),
            Just(Style::Backslash),
        ]
    }

    /// Part of a word, and how it is quoted.
    #[derive(Debug, Clone)]
    struct Piece {
        text: String,
        style: Style,
    }

    /// A word as someone might type it: one to three pieces, each quoted its own
    /// way, so `John Doe` could be written `John' D'"oe"`.
    fn any_word() -> impl Strategy<Value = Vec<Piece>> {
        vec(
            (any_text(), any_style()).prop_map(|(text, style)| Piece { text, style }),
            1..4,
        )
    }

    /// What the word says.
    fn text(word: &[Piece]) -> String {
        word.iter().map(|piece| piece.text.as_str()).collect()
    }

    /// How the word is typed.
    fn written(word: &[Piece]) -> String {
        word.iter()
            .map(|piece| piece.style.quote(&piece.text))
            .collect()
    }

    /// A quote that can be left open, and the message for a line that ends inside it.
    fn any_open_quote() -> impl Strategy<Value = (Style, &'static str)> {
        prop_oneof![
            Just((Style::Single, "unclosed single quote")),
            Just((Style::Double, "unclosed double quote")),
        ]
    }

    /// `Line::Blank` as no words, and an error as its message.
    fn parsed_words(line: &str) -> Result<Vec<String>, String> {
        match line.parse::<Line>() {
            Ok(Line::Blank) => Ok(Vec::new()),
            Ok(Line::Command(words)) => Ok(words.into_iter().collect()),
            Err(e) => Err(e.to_string()),
        }
    }

    proptest! {
        /// Any words, typed as quoted pieces and joined by runs of blanks, parse
        /// back to exactly those words.
        #[test]
        fn quoted_words_come_back_unchanged(
            words in vec(any_word(), 1..6),
            blanks in "[ \t]{1,3}",
            edges in "[ \t]{0,2}",
        ) {
            let typed: Vec<String> = words.iter().map(|word| written(word)).collect();
            let line = format!("{edges}{}{edges}", typed.join(&blanks));
            let said: Vec<String> = words.iter().map(|word| text(word)).collect();
            prop_assert_eq!(parsed_words(&line), Ok(said), "line: {:?}", line);
        }

        /// A line that ends inside a quote names that quote, whatever comes before
        /// it and whatever it holds: `"it's` is an unclosed double quote. The last
        /// word isn't empty, since an empty word is `''` in every style.
        #[test]
        fn a_line_ending_inside_a_quote_names_it(
            words in vec(any_word(), 0..4),
            last in "[^\n]+",
            (style, message) in any_open_quote(),
        ) {
            let quoted = style.quote(&last);
            let open = quoted
                .strip_suffix(['\'', '"'])
                .expect("a quoted word ends with its quote");
            let typed: Vec<String> = words.iter().map(|word| written(word)).collect();
            let line = format!("{} {open}", typed.join(" "));
            prop_assert_eq!(parsed_words(&line), Err(message.to_owned()), "line: {:?}", line);
        }
    }
}
