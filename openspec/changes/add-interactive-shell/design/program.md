# add-interactive-shell: program

Status: Locked on 2026-12-05 (Plannotator, "LGTM"), amended through A-8.

## Summary

```text
Cargo.toml            one binary package: dependencies, Ship's lints plus five of tarnish's own
clippy.toml           bool limits of 0, and the methods tarnish refuses
rust-toolchain.toml   1.100.0
.github/workflows/ci.yml   clippy, tests and fmt on Linux and macOS, every push
src/
├── main.rs      the main loop: owns the input and the last status; run_line; report
├── input.rs     Input (terminal or pipe), the prompt
├── line.rs      Line: FromStr, a private winnow grammar, the table-driven tests
├── command.rs   Command::resolve (which builtin, or a program), run, Flow
├── builtin.rs   cd, pwd, exit: argument types and what each does
├── program.rs   Program: the PATH search, starting a program and waiting for it
└── error.rs     ErrorCode, AppError, err!, reason
tests/smoke.rs   the piped P1 scenarios through the real binary (U-7)
README.md        Cyan's write-up
```

Each box in the architecture becomes one file, and each part of the domain `AGENTS.md` names (the grammar, the `PATH` search, running programs, the builtins) has a file a reviewer can open by its name.

## Rationale

This is a document-only plan. None of these files exists yet, and nothing here has been compiled. The shapes did run once, though: `prototype/today` built them, and its behavior was checked against bash (architecture A-1).

How the skeleton expresses the architecture:

| Architecture box | Where it lives |
|---|---|
| main loop | `main.rs`: `main` owns `Input` and `last`, `run_line` holds the `?`s, ~~`report` is the one `eprintln!`~~ (A-3) `report` is the one writer to stderr |
| `Input`, prompt | `input.rs` |
| `Line` | `line.rs`; its parsers are private, and `FromStr` is the only way in |
| `resolve` | `Command::resolve` in `command.rs` picks the builtin by name; argument types are in `builtin.rs`; the `PATH` search is `Program::find` in `program.rs` |
| `run` | `Command::run` hands off to `Builtin::run` or `Program::run` |
| `AppError` | `error.rs` |
| signal guard | ~~`main.rs`, installed by `start` before the input opens~~ (A-8) `input.rs`: `catch_signals`, called by `Input::open` when it picks `Terminal` |

The patterns each new item follows:

| Item | Follows |
|---|---|
| `ErrorCode::status` | `ship-core/src/error.rs:55`, `http_status`: the code decides the status, in one table |
| `AppError`, `err!` | `ship-core/src/error.rs:25` and `:288`, cut down: no serde and no data, and `pub(crate) use err` instead of `#[macro_export]`, since tarnish is a binary |
| `[lints]` | `ship/Cargo.toml:68` to `:81`, as `[lints]` in one package instead of a workspace, plus architecture decision 12 |
| `rust-toolchain.toml` | `ship/rust-toolchain.toml` |
| `ci.yml` | Ship's `ci.yml` build job: the same matrix, `rustup toolchain install`, `rust-cache`, clippy with `-D warnings`, tests with `--locked`. Ship's Zig, ALSA and Windows steps are dropped. |
| enum variants carrying named types, `CdTarget::Home`, `writeln!`, `.ok()`, `expect` | `docs/agents/code.md` |
| `Vec1` | `mitsein`, as Ship uses it |
| `tempfile` for the smoke test | Ship's dev-dependency |
| the grammar, `Line`, `Command`, `Program` | `prototype/today`, checked against bash |
| `#[cfg(test)] mod tests` in `line.rs` | no Ship precedent (Ship has no unit tests). Rust's usual place, and the tests go through `str::parse::<Line>`, the module's public surface. |
| the property tests in `line.rs` | no precedent (Ship doesn't use `proptest`). Like the table, it goes through `str::parse::<Line>`. |
| `tests/smoke.rs` | no precedent. Cargo builds the binary for integration tests and names it in `CARGO_BIN_EXE_tarnish`. |

One package, not a workspace: Ship splits into six crates, and tarnish is one binary. The `pub` items below are visible within the crate only, since there's no library.

## Skeleton map

### Added

Everything is added; the repository has no code yet.

`Cargo.toml` (slice 1; `proptest` arrives in slice 2 with the property test):

```toml
[package]
name = "tarnish"
version = "0.1.0"
edition = "2024"
publish = false

[dependencies]
mitsein = "0.10"
nix = { version = "0.31", default-features = false, features = ["fs"] }   # Errno::desc, unistd::access, (A-7) fcntl
rustyline = { version = "19", features = ["buffer-redux"] }   # (A-8) keeps keys typed ahead
signal-hook = { version = "0.4", default-features = false }   # (A-8) flag::register, in place of ctrlc
winnow = "1.0"

[dev-dependencies]
proptest = "1"
tempfile = "3"

[lints.rust]
unused_qualifications = "warn"
unsafe_code = "forbid"

[lints.clippy]
all = { level = "warn", priority = -1 }
absolute_paths = "warn"
redundant_clone = "warn"
dbg_macro = "warn"
undocumented_unsafe_blocks = "warn"
clone_on_ref_ptr = "warn"
allow_attributes = "warn"
allow_attributes_without_reason = "warn"
let_underscore_untyped = "warn"
unwrap_used = "warn"
print_stderr = "warn"
print_stdout = "warn"
struct_excessive_bools = "warn"
fn_params_excessive_bools = "warn"
```

`Cargo.lock` is committed, because tarnish is a binary and CI builds with `--locked`.

`clippy.toml` (slice 1):

```toml
max-struct-bools = 0
max-fn-params-bools = 0
disallowed-methods = [
    { path = "std::env::home_dir", reason = "falls back to the password file when HOME is unset; read std::env::var_os(\"HOME\")" },
    { path = "std::io::Stdin::lock", reason = "reads ahead past the current line; read piped input through Input::Pipe" },
    { path = "std::io::Stdin::lines", reason = "reads ahead past the current line; read piped input through Input::Pipe" },
    { path = "std::io::Stdin::read_line", reason = "reads ahead past the current line; read piped input through Input::Pipe" },
    { path = "std::io::stderr", reason = "errors are printed in one place: return an AppError and let report in main.rs print it" },  # A-3
]
```

`rust-toolchain.toml` (slice 1):

```toml
[toolchain]
channel = "1.100.0"
components = ["clippy", "rustfmt"]
```

`.gitignore` (slice 1): `/target`.

`.github/workflows/ci.yml` (slice 1):

```yaml
name: CI
on: [push, pull_request]                # FR-030: every push
permissions: { contents: read }
jobs:
  build:
    name: Clippy, tests and fmt (${{ matrix.os }})
    strategy: { fail-fast: false, matrix: { os: [ubuntu-24.04, macos-15] } }
    runs-on: ${{ matrix.os }}
    steps:
      - uses: actions/checkout@<pinned sha, as Ship>   # persist-credentials: false
      - run: rustup toolchain install
      - uses: Swatinem/rust-cache@<pinned sha, as Ship>
      - run: cargo fmt --check
      - run: cargo clippy --all-targets --locked -- -D warnings
      - run: cargo test --locked
```

`src/main.rs` (slice 1; ~~the signal guard in `start` arrives in slice 4~~ (A-8) `main` opens the input itself, and the signal guard lives in `input.rs`):

```rust
//! tarnish: a small interactive shell.

mod builtin;
mod command;
mod error;
mod input;
mod line;
mod program;

use std::process::ExitCode;

use crate::command::{Command, Flow};
use crate::error::AppError;                                            // A-8
use crate::input::{Input, Next};
use crate::line::Line;

/// Owns the input and the last status, the only state tarnish keeps. Each line
/// goes through `run_line`; `Flow::Exit`, `Next::End` and an error that
/// `Input::ends_at` picks (A-6) end the loop, and returning is the one way tarnish
/// ends (FR-002, FR-021). (A-8) A failure in `Input::open` ends tarnish with status 1
/// (D-3).
fn main() -> ExitCode;

/// Split, give meaning, run. Every `?` here lands in `main`'s one `report`.
fn run_line(text: &str, last: u8) -> Result<Flow, AppError>;

/// `tarnish: {e}` on stderr (FR-027). A failed write is skipped, as bash and zsh
/// skip it, so tarnish keeps going (A-3).
#[expect(clippy::disallowed_methods, reason = "the one place errors are printed")]
fn report(e: &AppError);
```

`src/input.rs` (`Pipe` in slice 1, `Terminal` and the prompt in slice 4):

```rust
use std::fs::File;
use std::io::{self, IsTerminal, Write};
use std::os::fd::AsFd;
use std::sync::atomic::AtomicBool;                                     // A-8

use nix::fcntl::{FcntlArg, OFlag, fcntl};                              // A-7
use rustyline::error::ReadlineError;
use rustyline::{Config, DefaultEditor};
use signal_hook::consts::{SIGINT, SIGQUIT, SIGTERM};                   // A-8
use signal_hook::flag;                                                 // A-8

use crate::error::{AppError, ErrorCode, err, reason};

/// Where lines come from, decided once at start.
pub enum Input {
    /// (A-7) stdin and stderr are both terminals: prompt, line editing, and this session's history,
    /// kept by rustyline with `auto_add_history` (FR-001). Boxed: the editor is
    /// large next to `Pipe`'s one file handle.
    Terminal(Box<DefaultEditor>),
    /// Anything else: no prompt, no editing (FR-002). A duplicate of stdin, read one
    /// byte at a time, so a program tarnish starts reads from right after this line
    /// (architecture decision 13).
    Pipe(File),
}

/// What one read gave back.
pub enum Next {
    Line(String),
    /// Ctrl-C at the prompt: the half-typed line is dropped, status unchanged (FR-025).
    Interrupted,
    /// Ctrl-D on an empty line, after writing `exit` to stderr (FR-023, D-5), or the
    /// end of piped input.
    End,
}

impl Input {
    /// `Terminal` when (A-7) stdin and stderr are both terminals, as POSIX `sh`
    /// defines an interactive shell, otherwise `Pipe` over
    /// `io::stdin().as_fd().try_clone_to_owned()`. (A-8) Picking `Terminal` also runs
    /// `catch_signals`, then builds the editor with `editor`.
    pub fn open() -> Result<Self, AppError>;
    /// Waits for the next line. `last` only feeds the prompt. (A-6) An `Err` is one
    /// bad line, or input that can't be read (`Unreadable`): at a terminal, any
    /// rustyline error other than Ctrl-C and Ctrl-D. (A-8) First it calls
    /// `set_blocking` on stdin, at a terminal too (FR-031).
    pub fn read(&mut self, last: u8) -> Result<Next, AppError>;

    /// (A-6) Whether tarnish ends at an error with this code instead of reading on
    /// (POSIX 2.8.1). Input that can't be read ends any shell. Piped input is a
    /// script, which also ends at a line that doesn't parse and at a failed `exit`.
    pub fn ends_at(&self, code: ErrorCode) -> bool;
}

/// One piped line, read a byte at a time up to its `\n`. A line that isn't valid
/// UTF-8, or that holds a NUL byte, is an error for that line only (D-4, A-4). A
/// failed read is `Unreadable`: `reading input: {reason}` (FR-031, A-6). (A-7) A read
/// that comes back `WouldBlock` hasn't failed: `set_blocking`, then read again.
fn read_piped(pipe: &File) -> Result<Next, AppError>;

/// (A-7) Clears `O_NONBLOCK`, which whoever started tarnish, or a program it ran,
/// may have left on the pipe (architecture decision 13). A failure is `Unreadable`.
/// (A-8) Takes any `AsFd`: `read` passes stdin before every line, and `read_piped`
/// passes the pipe when a read comes back `WouldBlock`.
fn set_blocking(input: impl AsFd) -> Result<(), AppError>;

/// (A-8) The flag the signal guard raises. Nothing reads it: having a handler is the
/// point (architecture decision 6).
static CAUGHT: AtomicBool = AtomicBool::new(false);

/// (A-8) Registers `CAUGHT` for SIGINT, SIGQUIT and SIGTERM, so an interactive tarnish
/// survives them and the program it starts, which doesn't inherit a handler, still
/// gets their default action (FR-026, FR-033).
fn catch_signals() -> Result<(), AppError>;

/// (A-8) rustyline's editor: `auto_add_history`, 500 lines with repeats kept (FR-001),
/// `PreferTerm`, the cursor-position check, and bracketed paste off (FR-034).
fn editor() -> Result<DefaultEditor, AppError>;

/// `~/src [1] $ `, built fresh from the current folder, `HOME` and the last status (FR-024).
fn prompt(last: u8) -> String;
```

`src/line.rs` (blanks and plain words in slice 1, quoting in slice 2):

```rust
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
    fn from_str(text: &str) -> Result<Self, AppError>;
}

// The grammar: one private parser per rule, each `fn(&mut &str) -> ModalResult<T>`.

/// Words separated by blanks. A backslash at the very end is dropped (FR-011).
fn words(input: &mut &str) -> ModalResult<Vec<String>>;
/// Pieces with no blank between them, joined: `a"b c"d` is one word (FR-008).
fn word(input: &mut &str) -> ModalResult<String>;
/// `'...'`: every character inside is literal (FR-005).
fn single_quoted(input: &mut &str) -> ModalResult<String>;
/// `"..."`: literal, except `\` before `"`, `\`, `$` or `` ` `` (FR-006).
fn double_quoted(input: &mut &str) -> ModalResult<String>;
/// `\x` outside quotes: the next character, taken literally (FR-007).
fn escaped(input: &mut &str) -> ModalResult<String>;
/// Plain text up to a blank, a quote or a backslash. `|`, `$` and the rest are text (FR-009).
fn bare(input: &mut &str) -> ModalResult<String>;
/// The closing quote, or the whole line fails with `message`, which the user sees.
fn closing<'s>(quote: char, message: &'static str) -> impl ModalParser<&'s str, char, ContextError>;
fn blanks<'s>(input: &mut &'s str) -> ModalResult<&'s str>;
fn blanks1<'s>(input: &mut &'s str) -> ModalResult<&'s str>;

#[cfg(test)]
mod tests {
    // Named tests: quoting bugs look right on screen (AGENTS.md, Tests). The table
    // pins each rule in the product paper; the property looks for combinations
    // nobody wrote down. Both go through `str::parse::<Line>`.

    use proptest::prelude::*;

    /// A line and what it must become. `Ok(&[])` is `Line::Blank`; `Err` holds the message.
    struct Case {
        line: &'static str,
        words: Result<&'static [&'static str], &'static str>,
    }

    /// One case for each of FR-004 to FR-011 at least (SC-003).
    #[test]
    fn lines_split_into_words_as_bash_splits_them();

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
        fn quote(self, word: &str) -> String;
    }

    /// Any text without a newline, which no line can hold. Includes `|`, `$` and
    /// the rest, so the property still holds once one of them gets a meaning.
    fn any_text() -> impl Strategy<Value = String>;
    fn any_style() -> impl Strategy<Value = Style>;

    // (A-5) Words are typed in pieces, and a second property covers open quotes.

    /// Part of a word, and how it is quoted.
    struct Piece {
        text: String,
        style: Style,
    }

    /// A word as someone might type it: one to three pieces, each quoted its own
    /// way, so `John Doe` could be written `John' D'"oe"`.
    fn any_word() -> impl Strategy<Value = Vec<Piece>>;
    /// What the word says.
    fn text(word: &[Piece]) -> String;
    /// How the word is typed.
    fn written(word: &[Piece]) -> String;

    /// A quote that can be left open, and the message for a line that ends inside it.
    fn any_open_quote() -> impl Strategy<Value = (Style, &'static str)>;

    /// `Line::Blank` as no words, and an error as its message.
    fn parsed_words(line: &str) -> Result<Vec<String>, String>;

    proptest! {
        /// Any words, typed as quoted pieces and joined by runs of blanks, parse
        /// back to exactly those words.
        #[test]
        fn quoted_words_come_back_unchanged(words in vec(any_word(), 1..6), blanks in "[ \t]{1,3}", edges in "[ \t]{0,2}");

        /// A line that ends inside a quote names that quote, whatever comes before
        /// it and whatever it holds: `"it's` is an unclosed double quote.
        #[test]
        fn a_line_ending_inside_a_quote_names_it(words in vec(any_word(), 0..4), last in "[^\n]+", (style, message) in any_open_quote());
    }
}
```

`src/command.rs` (`Program` in slice 1, `Builtin` in slice 3):

```rust
use mitsein::vec1::Vec1;

use crate::builtin::{Builtin, CdTarget, ExitWith};
use crate::error::{AppError, err};
use crate::program::Program;

/// What a line's words mean: a builtin, or a program that was found.
#[derive(Debug)]
pub enum Command {
    Builtin(Builtin),
    Program(Program),
}

/// What the main loop does next. The number is the new last status.
#[derive(Debug)]
pub enum Flow {
    Continue(u8),
    Exit(u8),
}

impl Command {
    /// Gives the words a meaning, like `File::open` builds a `File`. `cd`, `pwd` and
    /// `exit` win over `PATH` (FR-012), and their arguments are matched as slice
    /// patterns (`("pwd", [])`), the same way `CdTarget` and `ExitWith` match theirs.
    /// (A-6) `cd`'s and `pwd`'s arguments go through `operands` first. Any other name
    /// is `Program::find`. Reads the filesystem; changes nothing.
    pub fn resolve(words: Vec1<String>) -> Result<Self, AppError>;

    /// The only step with side effects.
    pub fn run(self, last: u8) -> Result<Flow, AppError>;
}
```

`src/builtin.rs` (slice 3):

```rust
use std::env;
use std::io::{self, Write};
use std::path::PathBuf;

use crate::command::Flow;
use crate::error::{AppError, err, reason};

#[derive(Debug)]
pub enum Builtin {
    Cd(CdTarget),
    Pwd,
    Exit(ExitWith),
}

/// Where `cd` goes. A bare `cd` is `Home`, never a `None`.
#[derive(Debug)]
pub enum CdTarget {
    Home,
    Dir(PathBuf),
}

/// What `exit` ends tarnish with. A bare `exit` is `LastStatus`.
#[derive(Debug)]
pub enum ExitWith {
    LastStatus,
    /// Already wrapped into 0 to 255: `300` is 44, `-1` is 255 (FR-021).
    Status(u8),
}

/// (A-6) `cd`'s and `pwd`'s arguments without a first `--`. Both follow POSIX's utility
/// syntax guidelines, where `--` only ends the options; `exit` doesn't (POSIX 2.15),
/// so its arguments never come through here.
pub fn operands(args: &[String]) -> &[String];

/// `[]` is `Home`, `[dir]` is `Dir`; more is `cd: too many arguments`, status 1 (FR-019).
impl TryFrom<&[String]> for CdTarget {
    type Error = AppError;
}

/// `[]` is `LastStatus`, `[n]` is `Status`. (A-6) A non-number is `Usage` (2) and more
/// arguments `ExitTooMany` (1); a terminal keeps running after either, and piped
/// input ends there (FR-022).
impl TryFrom<&[String]> for ExitWith {
    type Error = AppError;
}

impl Builtin {
    /// `cd` changes tarnish's own folder, reading `HOME` with `env::var_os` (FR-018,
    /// FR-019). (A-6) An empty `HOME` stays put with 0, as bash, zsh and dash do; an
    /// empty `Dir` goes to the OS, which refuses it, as POSIX requires. `pwd` writes `env::current_dir()` with `writeln!`, and a failed write
    /// is an `AppError` (FR-020). `exit` returns `Flow::Exit`.
    pub fn run(self, last: u8) -> Result<Flow, AppError>;
}
```

`src/program.rs` (slice 1):

```rust
use std::env;
use std::io;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::PathBuf;
use std::process;

use mitsein::vec1::Vec1;
use nix::errno::Errno;                                                 // A-7
use nix::unistd::{AccessFlags, access};

use crate::error::{AppError, err, reason};

/// A program that exists and that this user may run. Only `Program::find` builds
/// one, so `run` never meets a name it has to look up.
#[derive(Debug)]
pub struct Program {
    /// Always contains a `/`, so std runs this file instead of searching `PATH` again.
    path: PathBuf,
    /// As typed: `argv[0]` is the command the user wrote (FR-015).
    argv: Vec1<String>,
}

impl Program {
    /// A name with a `/` is a path (FR-013); any other name is searched on `PATH` (FR-014).
    pub fn find(argv: Vec1<String>) -> Result<Self, AppError>;

    /// Starts the program with tarnish's stdin, stdout, stderr and environment, plus
    /// `PWD` from the current folder (FR-018), and waits. The status is the exit code,
    /// or 128 plus the signal that ended it (FR-016). (A-7) A file the OS won't start
    /// for its format (`ENOEXEC`) runs as `/bin/sh -- {path} {args}` (FR-032, A-8).
    pub fn run(self) -> Result<u8, AppError>;

    /// The path as typed: 127 when it doesn't exist (A-7) or runs through a file, 126
    /// for a directory or any other reason it can't be reached (FR-017).
    fn at(name: &str) -> Result<PathBuf, AppError>;

    /// The first file on `PATH` this user may run, asked with `access` (decision 10).
    /// An empty entry means the current folder, written `./`; an unset `PATH` searches
    /// `/usr/bin:/bin` (D-2). A match the user can't run is skipped, and named with its
    /// full path and 126 if nothing later can run (FR-014, U-1).
    fn on_path(name: &str) -> Result<PathBuf, AppError>;
}

/// (A-7) Starts `command` with `PWD` from the current folder, and waits. `run` calls it
/// once for the program, and again with `/bin/sh` on `ENOEXEC`.
fn start_and_wait(command: &mut process::Command) -> io::Result<process::ExitStatus>;
```

`src/error.rs` (slice 1):

```rust
use std::fmt;
use std::io;

use nix::errno::Errno;

/// Why something failed. The status follows from it, in one table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    /// 1: (A-6) `cd` or `pwd` failed, a line wasn't text (D-4, A-4), or starting failed (D-3).
    Failed,
    /// 1: (A-6) `exit` with more than one argument (FR-022).
    ExitTooMany,
    /// 2: a malformed line, or `exit` with (A-6) an argument that isn't a number (FR-010, FR-022).
    Usage,
    /// 126: found, but can't be run (FR-017).
    CannotRun,
    /// 127: not found (FR-017).
    NotFound,
    /// 128: (A-6) input couldn't be read (FR-031).
    Unreadable,
}

impl ErrorCode {
    pub fn status(self) -> u8;
}

/// The one error type, printed as `tarnish: {message}` (FR-027). It has no
/// `From<io::Error>`, so `?` on an io result doesn't compile until the error
/// says what tarnish was doing and to which path (AGENTS.md, Errors).
#[derive(Debug)]
pub struct AppError {
    code: ErrorCode,
    /// Everything after `tarnish: `.
    message: String,
}

impl AppError {
    pub fn new(code: ErrorCode, message: String) -> Self;
    pub fn code(&self) -> ErrorCode;
}

impl fmt::Display for AppError {}

/// `err!(NotFound, "{name}: command not found")`
macro_rules! err {
    ($code:ident, $($fmt:tt)+) => { /* AppError::new(ErrorCode::$code, format!(...)) */ };
}
pub(crate) use err;

/// The OS's wording for an io error, without Rust's ` (os error N)` (decision 7).
pub fn reason(e: &io::Error) -> String;
```

`tests/smoke.rs` (slice 1, with cases added by slices 2 and 3):

```rust
// Named test: CI is the only place Linux runs, and this is the only check there that
// drives the real binary (U-7). Its blind spot: anything that needs a terminal.

use std::process::Command;

/// One piped script, and what tarnish must print and exit with.
struct Case {
    /// The lines piped into tarnish.
    script: &'static str,
    /// Built at run time where it depends on the OS: `cd /tmp; pwd` prints
    /// `/private/tmp` on macOS.
    stdout: String,
    stderr: &'static str,
    status: i32,
}

/// Pipes `script` into `CARGO_BIN_EXE_tarnish`, run in a fresh `tempfile` folder
/// with `HOME` set to it and `PATH=/usr/bin:/bin`.
fn run(script: &str) -> process::Output;

#[test]
fn piped_p1_scenarios();
```

`README.md` (started in slice 1, updated by every slice that changes what a user sees, finished in slice 4; see D-6).

### Moved

None.

### Replaced

None. `prototype/` is throwaway: before slice 1 it is captured on a branch and removed from the main branch (see Build order).

### Untouched

`AGENTS.md`, `docs/agents/code.md`, `openspec/` (apart from this paper), `.agents/` and `.claude/`.

## Invariants

Each invariant from the architecture paper, and what holds it in the skeleton:

| Invariant | Held by |
|---|---|
| a command has at least one word | `Line::Command(Vec1<String>)`, `Command::resolve(words: Vec1<String>)` and `Program.argv: Vec1<String>` |
| a blank line runs nothing | `Line::Blank`, which `FromStr` returns when `Vec1::try_from` finds no words; `run_line` returns `Flow::Continue(last)` |
| `run` never meets a program that wasn't found | `Program`'s fields are private, and `Program::find` is its only constructor |
| `Program.path` contains a `/` | the same private fields: `at` only sees names with a `/`, and `on_path` writes an empty `PATH` entry as `./` |
| builtin arguments are valid before anything runs | `CdTarget` and `ExitWith` come out of `TryFrom<&[String]>`; `pwd`'s are a slice pattern in `resolve` |
| every io error carries what tarnish was doing and the path | `AppError` has no `From<io::Error>`; `reason` gives the OS's wording for the message |
| every error is printed once, with the prefix, on stderr | ~~`report` in `main.rs`, the only `#[expect(clippy::print_stderr)]`~~ (A-3) `report` in `main.rs`, the only `#[expect(clippy::disallowed_methods)]` for `std::io::stderr`; `print_stderr` still refuses `eprintln!` |
| the last status has one writer | `last` is a local in `main`; `run_line` and `Input::read` take it by value |
| the current folder and `PWD` are never stored | `Program::run` sets `PWD` from `env::current_dir()` for each program; `prompt` asks every time |
| `HOME` unset stays unset | `clippy.toml` refuses `std::env::home_dir` |
| tarnish has no `unsafe` code | `unsafe_code = "forbid"` in `[lints.rust]` |
| a bool never stands in for a missing type | the bool lints at 0 in `clippy.toml`. The skeleton has no bool field or argument. |
| writing output can fail without a panic | `print_stdout`; `pwd` uses `writeln!` |
| (A-6) piped input ends where POSIX ends a script | `Input::ends_at`, the one match that decides which `ErrorCode`s end tarnish; `main` asks it after `report` |
| tarnish never reads past the line it runs | `Input::Pipe` reads a byte at a time; `clippy.toml` refuses `Stdin::lock`, `lines` and `read_line`; the smoke test's `head -n 1` case |
| tarnish survives Ctrl-C ~~and the program doesn't~~ (A-8), Ctrl-\ and SIGTERM at a terminal, and the program doesn't | ~~`start` installs the guard before `Input::open`~~ (A-8) `Input::open` calls `catch_signals` when it picks `Terminal`; slice 4's pseudo-terminal probe |

## Decisions to confirm

D-1 to D-7 settled as recommended in chat on 2026-12-05: "i agree with your suggestions".

1. **D-1: the smoke check is a Rust integration test,** `tests/smoke.rs`, which `cargo test` already runs on both systems in CI. The other choice is a shell script that CI runs as its own step. Recommendation: the Rust test. It needs nothing extra in CI and no shell tricks that differ between bash 3.2 and 5.
2. **D-2: with `PATH` unset, tarnish searches `/usr/bin:/bin`.** bash, zsh and dash all still run `date` when `PATH` is unset, each from its own built-in list, and `/usr/bin` and `/bin` are the only folders all three lists share (both are also in macOS's `getconf PATH`). An empty `PATH` means only the current folder, as in bash and dash (zsh finds nothing). The product paper didn't cover this, so it went into FR-014 as product amendment A-2. Recommendation: `/usr/bin:/bin`.
3. **D-3: a failure while starting ends tarnish with status 1.** This covers installing the signal guard, duplicating stdin, and starting the line editor. Each of these is close to impossible, and carrying on would silently break FR-026, FR-002 or FR-001. Recommendation: report the error and exit 1.
4. **D-4: a piped line that isn't valid UTF-8 fails on its own.** The message is `tarnish: input is not valid UTF-8`, with status 1, and the next line still runs (FR-002). The other choice is replacing the bad bytes, which would hand the program different bytes than the user wrote. Recommendation: fail that line. (A-4) A line holding a NUL byte fails the same way, with `tarnish: input has a NUL byte`. POSIX says shell input "shall consist of characters and shall not contain the NUL character" (`sh`, INPUT FILES, https://pubs.opengroup.org/onlinepubs/9799919799/utilities/sh.html), so both halves of that rule get the same treatment. bash and dash drop the byte instead.
5. **D-5: Ctrl-D's `exit` goes to stderr.** That's where bash writes it, checked through a pseudo-terminal, so `tarnish > out.txt` doesn't put `exit` in the file. Recommendation: stderr.
6. **D-6: README authorship.** Each slice updates the README for what it changed, written in Cyan's voice (the `style` skill's voice reference). Slice 4 drafts the design section and "what I'd add next", and Cyan rewrites them before sharing. Recommendation: as written.
7. **D-7: create the GitHub repository before slice 1.** That way CI checks every slice on Linux, which is the only place Linux runs. Creating it is outward-facing, so it waits on Cyan's go-ahead, and whether it starts public or private is his call. Recommendation: create it before slice 1. (A-2) Settled: created before slice 1 and made public. This change's code goes into `main` through one pull request from the branch `add-interactive-shell`, one commit per slice.
8. **D-8: ~~one permanent property test~~ (A-5) permanent property tests on the lexer,** added in chat after the draft: any words, each quoted one of three ways, parse back unchanged. (A-5) Each word is typed as one to three pieces, each quoted its own way, and words are joined by runs of spaces and tabs; a second property checks that a line ending inside a quote names that quote. It covers the cases the table can't predict, and unlike a comparison with bash it keeps holding when a later feature gives `|` or `$` a meaning. A throwaway comparison with bash on random lines still runs in slice 2. Settled in chat: "perfect! go for it!".

## Build order

Before slice 1: `git init`, commit the papers, `AGENTS.md`, `docs/` and `.agents/`, then commit `prototype/` to a throwaway branch (`prototype/shape-2`) with a note of what it settled, and keep it out of the main branch. ~~Push only once D-7 is settled.~~ (A-2) Done and pushed on 2026-12-06.

Each slice ends with `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` passing locally, then CI passing on both systems once the repository exists. Each probe is a throwaway script that drives the real binary and compares it with bash, and it is deleted afterwards. Behavior a user can see lands together with its README update.

1. **Run a program from piped input.**
   Files: `Cargo.toml`, `Cargo.lock`, `clippy.toml`, `rust-toolchain.toml`, `.gitignore`, `ci.yml`, `main.rs` (without the signal guard), `error.rs`, `input.rs` (`Pipe` only), `line.rs` (`words`, `word`, `bare`, `blanks`, so words are split on blanks only), `command.rs` (`Command::Program` only), `program.rs`, `tests/smoke.rs`, `README.md`.
   Delivers: `printf '/bin/echo hi\nnosuchcmd\n' | tarnish` prints `hi`, then `tarnish: nosuchcmd: command not found`, and exits 127. FR-002, FR-003, FR-004 (blanks), FR-013 to FR-017, FR-027.
   Needs: nothing.
   Checks: smoke cases for running a program, `nosuchcmd` (127), a file without execute permission (126), a directory (126), and `head -n 1` followed by `payload` printing `payload`. A probe compared with bash: U-1's full path, a mode-`0001` file skipped for a later match (FR-014), `./closed/x` (126), an empty `PATH` entry running `./x`, `PATH` unset (D-2), and a program killed by `TERM` (143).

2. **Quoting.**
   Files: `line.rs` (the quote, escape and closing rules, the trailing backslash, the table and property tests), `Cargo.toml` (`proptest`), `tests/smoke.rs`, `README.md`.
   Delivers: `printf '[%s]' "two  spaces" 'single quoted' a"b c"d ''` prints `[two  spaces][single quoted][ab cd][]`; `echo 'abc` prints `tarnish: unclosed single quote` and sets 2. FR-004 to FR-011.
   Needs: slice 1.
   Checks: the table test passes with a case for each of FR-004 to FR-011 (SC-003), and the property test passes; smoke cases for the P1 `printf` line, the unclosed quote, and P2's `ls | wc` and `echo $HOME`; a probe comparing each row of the product paper's quoting table with bash; and a throwaway fuzz probe that runs thousands of random lines built from ~~`a`, blanks, `'`, `"`, `\`, `$` and `|`~~ (A-1) `a`, blanks, `'`, `"` and `\` through `printf '<%s>'` in both bash and tarnish and expects the same output or the same error status. The README says the lexer was checked against bash this way.

3. **cd, pwd and exit.**
   Files: `builtin.rs`, `command.rs` (`Command::Builtin`, the name match in `resolve`), `main.rs` (`Flow::Exit`), `tests/smoke.rs`, `README.md`.
   Delivers: `printf 'cd /tmp\npwd\ncd\npwd\nexit 3\n' | tarnish` prints the canonical `/tmp`, then `$HOME`, and exits 3. FR-012, FR-018 to FR-022.
   Needs: slice 1.
   Checks: smoke cases for that script, `false` then `exit` (1), ~~`exit abc` (message, and tarnish keeps running)~~ (A-6) `exit abc` (message, status 2), `cd /nope` (message, folder unchanged), `cd ~` (plain text). A probe compared with bash: every builtin message in the product paper's Interface, (A-6) `cd ''` (message, 1), `cd -- /usr`, `pwd --`, an empty `HOME` (stays, 0), `printenv PWD` after `cd`, `exit 300` and `exit -1`, and `pwd` into a closed pipe, which reports a write error instead of panicking.

   (A-6) Then one more commit for POSIX's error rules. Files: `error.rs` (`ExitTooMany`, `Unreadable`), `input.rs` (`ends_at`, a failed read), `main.rs` (asks `ends_at`), `builtin.rs` (`exit 1 2` as `ExitTooMany`), `tests/smoke.rs`, `README.md`. Delivers: piped input ends at an unclosed quote (2), `exit abc` (2) and `exit 1 2` (1), and `tarnish < /tmp` prints `tarnish: reading input: Is a directory` and exits 128. FR-002, FR-022, FR-031. Checks: smoke cases for the unclosed quote and `exit abc` each followed by `echo next`, which no longer runs, and `exit 1 2`; a probe for the failed read.

   (A-7) Then one commit for the final review's fixes. Files: `input.rs` (`set_blocking`), `program.rs` (`/bin/sh` on `ENOEXEC`, `NotADirectory` as not found, `start_and_wait`), `tests/smoke.rs` (a script without `#!`, the rename), `README.md`. Delivers: an executable script without `#!` prints its output on Linux too, `/etc/hosts/x` sets 127, and a pipe left nonblocking is read on instead of ending tarnish. FR-017, FR-031, FR-032. Checks: the smoke case for the script, seen failing on Linux CI before the fix; probes for a pipe left nonblocking by whoever started tarnish and by a program it ran, and for `/etc/hosts/x`.

4. **The terminal, the README and the final pass.**
   Files: `input.rs` (`Terminal`, `prompt`, Ctrl-D), `main.rs` (`start` with the signal guard), `README.md` (finished, including the design and "what I'd add next").
   Delivers: typing into tarnish in a terminal, with the prompt, editing, history and Ctrl-C behaving as in the product paper, and the README FR-029 asks for, naming every feature in the product paper's first non-goal. FR-001, FR-023 to FR-026, FR-028 to FR-030.
   Needs: slices 1 to 3. Its probes walk all of them.
   Checks: a pseudo-terminal probe (Python's `pty`, with `pyte` to read the screen) covering the four prompt forms in Interface, Ctrl-C at the prompt (line dropped, status unchanged), Ctrl-C during `sleep 30` (prompt shows `[130]`, tarnish stays), ↑ bringing back an earlier line, ← and → moving the cursor, and Ctrl-D printing `exit` on stderr and exiting with the last status, (A-6) and tarnish staying after `exit abc`, `exit 1 2` and an unclosed quote, (A-7) and no prompt when stderr goes to a file. CI can't see any of this; that is the smoke test's stated blind spot. Then the final pass: a fresh probe across every P1 and P2 scenario, SC-002's script comparing stdout, stderr and status with bash for every behavior where bash, zsh and dash agree, CI passing on the commit to share (SC-004), and a read of the README against FR-029.

   (A-8) Then one commit for slice 4's review fixes. Files: `Cargo.toml` and `Cargo.lock` (signal-hook in place of ctrlc, rustyline's `buffer-redux`), `input.rs` (`catch_signals`, `editor`, `set_blocking` before every line), `main.rs` (`start` removed), `program.rs` (`--`), `README.md`. Delivers: at a terminal tarnish survives `kill -TERM`, `kill -QUIT` and Ctrl-\, keeps lines typed while a program runs, runs pasted lines in turn, keeps 500 lines of history with repeats, and hands each program a blocking stdin; from a pipe, Ctrl-C ends it. FR-001, FR-026, FR-031, FR-033, FR-034. Checks: a pseudo-terminal probe for each of those, compared with bash, zsh and dash, plus the slice 4 checks again.

## Deviation log

Slice 1:

- Each item arrives with the slice that first uses it: `Input::Terminal`, `Next::Interrupted`, `Command::Builtin`, `Flow::Exit`, `start`, the `last` parameter of `Input::read` and `Command::run`, and the rustyline and ctrlc dependencies. Landing them early would mean silencing `dead_code`.
- Until slice 2, quotes and backslashes are plain text and words split on blanks only. `Line::from_str` turns a grammar failure into `syntax error at column N` (`Usage`), which no slice-1 line can reach; slice 2's quote labels replace it.
- New items: `DEFAULT_PATH` in `program.rs`; `read_piped` reads with `File::bytes()` under `#[expect(clippy::unbuffered_bytes)]`; D-3's message for a failed duplicate is `duplicating stdin: {reason}`.
- A failed read of piped input counts as the end of input, quietly, with the last status. bash, zsh and dash all do this (probed with `< /`: no output, status 0). Reporting it instead had made a repeating read error print forever.
- `Program::at` asks `access` for `X_OK`, as `on_path` does, so a `Program` is always one this user may run. A program that fails to start is named by the path that was found, and the first `PATH` match that can't run keeps the OS's reason instead of a fixed `Permission denied`.
- When the current folder no longer exists, a program starts without `PWD`, instead of inheriting the `PWD` tarnish started with, which names some other folder.

Slice 2:

- `Line::from_str` takes the user's message from the failure's label with `expect`, replacing slice 1's `syntax error at column N` stand-in. Every rule but `closing` accepts any character, so a missing closing quote is the only way the grammar fails, and every `closing` carries a label. The 6,000-line fuzz probe and the property test back this up.
- P2's `ls | wc` smoke check compares tarnish with `ls` run directly on `|` and `wc`, because GNU and macOS `ls` word a missing file differently. A first version created both files instead, which tested a different scenario.
- The property test joins words with single spaces; the table covers runs of blanks and a tab on its own. Its module also imports `proptest::collection::vec` and `super::Line`.

Slice 3:

- `ExitWith::try_from` trims spaces and tabs around the number, takes a sign, and parses it as an `i64` before wrapping it with `rem_euclid(256)`. bash, zsh and dash all take `+5`, `' 5'` and `'5 '` as 5, and bash refuses anything past 64 bits, so `exit 99999999999999999999` is `numeric argument required`. `--` gets no special meaning: bash and zsh read `exit --` as a bare `exit`, dash calls it an illegal number, and tarnish reports it like any other non-number.
- ~~An empty folder name, from `cd ''` or a bare `cd` with `HOME` set to the empty string, stays put with status 0, as bash, zsh and dash all do. `set_current_dir("")` would fail with `No such file or directory`.~~ (A-6) An empty `HOME` stays put with status 0, as bash, zsh and dash all do; `cd ''` goes to the OS, which refuses it with `No such file or directory`, as POSIX requires.
- `pwd` has two messages of its own, in bash's shape: `pwd: write error: {reason}` when stdout can't be written (bash 3.2 prints `pwd: write error: Broken pipe`), and `pwd: error retrieving current directory: {reason}` when `env::current_dir()` fails, such as after the folder was removed. bash, zsh and dash print the path they remember there; tarnish keeps no path, which follows from the physical `pwd` in Non-goals.
- `main` returns from inside the loop on `Flow::Exit`.
- The smoke test's `run` creates its folder and hands it to `run_in(dir, script)`, so the `cd /tmp`, `pwd`, `cd`, `pwd`, `exit 3` check can build the folder's canonical path. That check sits after the loop, like `ls | wc`. The `cd /nope` case is the product paper's piped example, which needs no run-time value.
- With no table case left that builds its output at run time, `Case.stdout` is `&'static str` like `stderr`. Each `exit` check is followed by `echo after`, so it fails if `exit` doesn't end the loop, and `exit abc` on its own line pins its status 2 (found in review: a later line had hidden both).
- `pwd` writes the path's bytes with `write_all` instead of `writeln!` with `display()`, which would swap a folder name that isn't UTF-8 for replacement characters (FR-020: as the OS reports it). Found in review. macOS refuses such names, so it was checked by reading, not by a run.

POSIX's error rules (A-6):

- `exit abc` followed by `echo next` now pins the message, the status 2 and the stop in one smoke case, so the case with `exit abc` on its own line went away.
- `Input::ends_at` matches only on `Pipe` for now; slice 4's `Terminal` arm answers yes for `Unreadable` alone.

The final review's fixes (A-7):

- The smoke case for a script without `#!` writes the script with `sh -c`, since tarnish has no redirects. On Linux CI before the fix it failed with `tarnish: ./hello: Exec format error` and 126; on macOS it passed either way, because macOS's `posix_spawnp` falls back to `sh` on its own (probed: plain `posix_spawn` fails there with `Exec format error`).
- The fallback starts `/bin/sh` with its default argv[0] and the path as its first operand, so the script's `$0` is its path. POSIX also allows the command name there.
- The nonblocking fix has no smoke case~~: it needs the next line to arrive after tarnish starts reading, which a test can only arrange with a sleep~~ (A-8). A test could arrange it without a sleep, by keeping the pipe's read end and waiting for tarnish to clear the flag before writing the line, but a new permanent test needs Cyan's approval. Probed instead, with the pipe left nonblocking by the launcher and by a program tarnish ran; without the fix the second printed `tarnish: reading input: Try again` and exited 128.

Slice 4:

- The editor draws on the terminal, not on stdout: `Config::builder().behavior(Behavior::PreferTerm)`. POSIX has an interactive shell write its prompt to stderr, and bash does, but rustyline 19's default `Behavior::Stdio` draws the prompt and the line being edited on stdout (`rustyline-19.0.0/src/tty/unix.rs:1411`). Probed through a pseudo-terminal with `tarnish > out.txt`: under the default the file held the prompt and every editing escape; under `PreferTerm`, which opens `/dev/tty` (`:1401`), it held `one\nabcdX`, byte for byte what bash's held. tarnish only picks `Terminal` when stderr is a terminal (A-7), so `/dev/tty` is in practice where stderr points. If `/dev/tty` can't be opened, rustyline falls back to stdin and stdout.
- `check_cursor_position(true)` as well, found in the final pass: rustyline draws the prompt from the start of the line and clears it, so `printf '[%s]' a` printed nothing visible. Now it asks the terminal where the cursor is and starts a new line first, as zsh does (bash draws its prompt right after the output). It also leaves `^C` on its own line after Ctrl-C stops a program, as bash does. rustyline skips the check when typed-ahead keys are waiting.
- `TERM=dumb` is a gap rustyline doesn't let tarnish close: it treats that terminal as unsupported, reads without editing, and writes the prompt to stdout whatever `Behavior` says (`rustyline-19.0.0/src/lib.rs:703`). Probed: `/private/tmp $ ` landed in `out.txt`.
- Ctrl-D's `exit` is written in `Input::read` under a second `#[expect(clippy::disallowed_methods)]`, because it isn't an error and so doesn't belong in `report`. `Input::open` needs a third, on the one `let` that asks `io::stderr().is_terminal()`, which the A-7 skeleton's imports already implied. `report` is still the one place errors are printed, but no longer the only `#[expect]` for `std::io::stderr`. rustyline ends the line before it returns, so `exit` sits on the line under the prompt, where bash writes it on the prompt line.
- The prompt matches bash's `\w`, probed: an unset or empty `HOME`, or a `HOME` of `/`, gives the full path, and `HOME=/usr` makes `/usr/bin` into `~/bin`. Two edges differ. `HOME` is compared by path components, so `HOME=/usr/` in `/usr` shows `~`, where bash shows `/usr`. When the current folder has been removed, the prompt leaves the folder out (`$ `, or `[1] $ `), where bash shows the path it remembers; tarnish keeps none (the physical `pwd` in Non-goals).
- D-3's messages: ~~`installing the Ctrl-C guard: {e}` with ctrlc's own wording~~ (A-8) `catching signals: {reason}`, and `starting the line editor: {reason}`. A private `readline_reason` gives the OS's wording for rustyline's `Io` and `Errno` errors, through `reason` and `Errno::desc`, and rustyline's own text for the rest; `Input::read` uses it for `reading input: {reason}` too.
- ~~`main` handles `Next::Interrupted` with `continue`, so the status stays (U-2).~~ Replaced in the cleanup after merging, below.

Slice 4's review fixes (A-8):

- The signal guard registers a static `AtomicBool` that nothing reads, with `flag::register`, which takes a `&'static AtomicBool` as well as an `Arc`. signal-hook's safe API has no handler that does nothing.
- rustyline is built without its `signal-hook` feature, which the first version turned on. With it, rustyline left SIGINT alone, and `kill -INT` at the prompt kept the half-typed line, where bash drops it and POSIX's vi-mode editing ends the line on a SIGINT "generated by typing the interrupt character or by other means" (`sh`, EXTENDED DESCRIPTION). Probed both ways.
- Ctrl-\ at the prompt drops the line, like Ctrl-C, and bash drops it too. Probed.
- `editor` maps errors with a `failed` closure, because rustyline's `max_history_size` and `history_ignore_dups` return a `Result`, though neither can fail in rustyline 19 (`config.rs:559`, `:571`).
- `read_piped` keeps its `WouldBlock` arm. With `set_blocking` before every line, it only matters when whoever started tarnish switches the pipe to nonblocking while tarnish waits on it.
- The `--` in the `/bin/sh` fallback only matters on Linux. On macOS the C library's own fallback runs first and leaves `--` out, so a script without `#!` at a path starting with `-` fails there (`-dir/x: -d: invalid option`, status 2). Nothing checks the `--` on Linux; the smoke case covers the fallback itself.
- Removing ctrlc took nix 0.32, `objc2`, `block2` and `dispatch2` out of `Cargo.lock`.
- The README's rough edges were each probed or read in rustyline's source. A line typed ahead for `head` runs as a command once `head` ends (probed). A key pressed during the cursor-position question is read in place of the answer (`tty/unix.rs:1196`). `PreferTerm` opens `/dev/tty` (`:1400`). More than 1024 open files panics in nix's `select` (`nix-0.31.4/src/sys/select.rs:24`, status 101): probed with 1,100 files open, while 900 was fine.

The README (task 4.3):

- Cut from about 2,700 words to 580, in the shape of Ship's README: what works, rough edges, building and running, the design and what comes next. A comment at the top says what stays out, and every edge case and comparison with bash is left to the specs, which it links. Approved in chat: "alright it works! let's commit this here!".
- D-6: the design and "what I'd add next" sections were drafted from the reasons Cyan gave in chat while planning, and he approved them in place of rewriting them.

The cleanup after merging:

- `run_line` matches both `Line` variants instead of `let ... else`, so a new kind of line has to be handled there before it compiles.
- `Next::Interrupted` is gone. `read_typed` asks again after Ctrl-C itself, the way `read_piped` handles its own edge cases, so `main` only sees `Line` and `End`. The status still stays (U-2), probed through a pseudo-terminal.
- `Command::resolve` matches on the name alone, and `pwd`'s arguments are a slice pattern like `cd`'s and `exit`'s. `Builtin::run` hands `cd` and `pwd` to functions of their own.
- `prompt` is built from its three parts, with `with_tilde` writing `HOME` as `~`. Probed against the old build with five `HOME` values; every prompt matched.
- `blanks` and `blanks1` are winnow's `space0` and `space1`, which take the same spaces and tabs.
- Comments say what the code can't: a one-line doc on each type and public function, and a short reason where a line would look wrong without one. Requirement ids, decision numbers and how other shells compare are left to the papers and specs. `docs/agents/code.md` now says so.
- Approved in chat: "the rest look a lot cleaner, and comments. let's do all of these on a new branch".

The design review after the cleanup:

- `Builtin::parse` matches the name and checks the arguments, returning `None` for a name that isn't a builtin, so `resolve` no longer knows which builtins strip `--`. It returns `Option<Result<..>>`: whether the name is a builtin is settled first, then its arguments. `operands` is private, and `CdTarget::try_from` strips `--` itself.
- `Input::ends_at` matches every `ErrorCode`, so a new code needs its own decision. `ErrorCode` no longer derives `PartialEq` or `Eq`.
- `start_and_wait` is split: `Program::spawn` starts the program, with the `/bin/sh` fallback on `ENOEXEC`, and `run` waits on the child. The fallback now plainly covers only starting, and pipes will need to start every program before waiting.
- Left alone: `Next` stays rather than becoming `Option<String>`, since end of input gets a name, not a `None`.
- Approved in chat: "sounds good. let's change these!".

## Amendments

### A-8 (2026-12-07): slice 4's review fixes

Follows product and architecture A-8. `Input::open` installs the signal guard itself, through a new `catch_signals` using signal-hook, so `main.rs` loses `start` and ctrlc leaves the build. A new `editor` sets rustyline up, `set_blocking` takes any `AsFd` and runs on stdin before every line, and the `/bin/sh` fallback passes `--` before the path. The fixes land as one commit after slice 4's. Approved in chat: "sounds good! make those fixes!". Renamed: Ctrl-C guard → signal guard. Touches the file map, the `Cargo.toml`, `main.rs`, `input.rs` and `program.rs` skeletons, Invariants, D-3, and slice 4.

### A-7 (2026-12-07): the final review's fixes

Follows product and architecture A-7. `read_piped` calls a new `set_blocking` when a read comes back `WouldBlock`, `Program::run` starts the program through a new `start_and_wait` and retries with `/bin/sh` on `ENOEXEC`, `Program::at` gives 127 for a path through a file, and `Input::open` picks `Terminal` only when stdin and stderr are both terminals. The fixes land as one commit after slice 3's. Renamed: `piped_p1_scenarios_match_bash` → `piped_p1_scenarios`, since some of its cases now differ from bash on purpose. Approved in chat: "sunds good. go for it". Touches the `Cargo.toml`, `input.rs`, `program.rs` and `tests/smoke.rs` skeletons, and the slice 3 and 4 checks.

### A-6 (2026-12-06): POSIX first

Follows product and architecture A-6. `ErrorCode` gains `ExitTooMany` (1) and `Unreadable` (128), `Input::ends_at` says which codes end tarnish, and `main` asks it after each `report`. `read_piped` turns a failed read into `Unreadable` instead of `Next::End`. `operands` drops a first `--` for `cd` and `pwd`, and `cd` stays put for an empty `HOME` but hands an empty `Dir` to the OS. The `cd` and `--` changes land in slice 3; the error rules land as their own commit after it. Approved in chat: "yep i agree with all of those", and "Stay put, 0" for an empty `HOME`. Touches the `main.rs`, `input.rs`, `command.rs`, `builtin.rs` and `error.rs` skeletons, Invariants, and the slice 3 and 4 checks.

### A-5 (2026-12-06): the property tests type words the way people do

The first property only fed the parser words quoted wholly in one style and joined by one space, so `a"b c"d`, runs of blanks and tabs, and the error path were left to the table. Now each word is one to three pieces, each quoted its own way, joined by runs of spaces and tabs, and a second property cuts the closing quote off a last word and expects that quote's message. Each was seen failing: tabs no longer splitting words (shrunk to two `''` words with a tab between them), and the two messages swapped (shrunk to `'a`). Renamed: `any_word` → `any_text`; `any_word` now builds a word from `Piece`s. Approved in chat: "go for 1 and 2 then!". Touches D-8, the `line.rs` test skeleton and the Rationale table.

### A-4 (2026-12-06): a line with a NUL byte fails on its own

The slice 2 review found that a NUL byte in a piped line reached `Program::run`, where Rust refused it with `nul byte found in provided data` and 126. Probed: bash and dash drop the byte, zsh does neither. POSIX leaves the shell's behavior open but puts NUL and non-characters in one rule about the input, so the NUL case now fails its line like invalid UTF-8 (D-4): `tarnish: input has a NUL byte`, status 1, and the next line still runs. Approved in chat: "makes sense. let's go with your pick". Touches D-4 and `read_piped`; adds a requirement to `specs/piped-input`.

### A-3 (2026-12-06): a failed write to stderr doesn't stop tarnish

Follows architecture A-3. `report` writes with `writeln!` to `std::io::stderr` and skips a failed write with `.ok()`, as bash and zsh do, instead of panicking in `eprintln!`. `clippy.toml` refuses `std::io::stderr` everywhere else, and `print_stderr` still refuses `eprintln!`. Approved in chat: "sounds good with your thing. i agree with your uestion!". Touches the `clippy.toml` and `main.rs` skeletons, the Rationale table and the printing invariant.

### A-2 (2026-12-06): a public repository, and one pull request for the code

The repository was created before slice 1, as D-7 recommended, and made public. Each slice is one commit on the branch `add-interactive-shell`, pushed so CI checks it on both systems, and one pull request carries them all into `main` for Cyan to merge. The pull request holds only what applying this change adds; the papers and setup went straight to `main`. Approved in chat: "make it public! and the pr is only for the code we're gonna add from applying the change, not everything else". Touches D-7, Build order.

### A-1 (2026-12-06): the fuzz probe leaves out `$` and `|`

Slice 2's fuzz probe expects the same result from bash and tarnish, but a bare `$` or `|` means something to bash and is plain text to tarnish, so those lines would always disagree. The probe now builds lines from `a`, blanks, `'`, `"` and `\` only. The spec's fixed cases and the property test still cover `$` inside double quotes. Approved in chat: "whatever's easier". Touches Build order, slice 2.
