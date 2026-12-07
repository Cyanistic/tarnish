# Proposal

## Why

tarnish doesn't exist yet. The goal is a small interactive shell that runs any program on `PATH` and has the builtins `cd`, `pwd` and `exit`, behaves the way a bash user expects, and is built so the next features (pipes, redirects, variables) have an obvious place to go. The locked papers in `design/` (`product.md`, `architecture.md`, `program.md`) are the source of truth; this proposal and its specs are drawn from them.

## What Changes

- A new Rust binary, `tarnish`, that reads lines from a terminal (prompt, line editing, history) or from a pipe (no prompt), splits them into words with bash's quoting rules, and runs each one.
- Builtins `cd`, `pwd` and `exit`, which win over programs of the same name.
- A `PATH` search written in tarnish, with bash's statuses and wording when a command can't be found or run.
- Ctrl-C and Ctrl-D handling at the prompt and while a program runs.
- Every character tarnish gives no meaning to (`|`, `$`, `>` and the rest) stays plain text, so later features add meaning without removing anything.
- A README, permanent tests for the lexer, a smoke test that pipes scenarios through the real binary, and CI on Linux and macOS.

## Capabilities

### New Capabilities

- `command-line-syntax`: how a line becomes words: blanks, single and double quotes, backslashes, blank lines, and which characters stay plain text.
- `command-execution`: what a command means and how it runs: builtins first, paths with `/`, the `PATH` search, a program's arguments and environment, and the statuses when it can't run.
- `builtin-commands`: what `cd`, `pwd` and `exit` do with their arguments, and how each fails.
- `interactive-session`: using tarnish at a terminal: the prompt, line editing and history, and Ctrl-C and Ctrl-D.
- `piped-input`: running lines from a pipe: no prompt, every line in order, and never reading past the line being run.
- `error-reporting`: the one format every error uses, on stderr.

### Modified Capabilities

None. There are no existing specs.

## Impact

- New code: a single binary crate (`src/main.rs`, `input.rs`, `line.rs`, `command.rs`, `builtin.rs`, `program.rs`, `error.rs`), a smoke test in `tests/`, and a README.
- New dependencies: `mitsein`, `nix`, `rustyline`, `signal-hook` and `winnow`; `proptest` and `tempfile` for tests only.
- New configuration: `Cargo.toml` with lints, `clippy.toml`, `rust-toolchain.toml` pinned to 1.100.0, and a CI workflow.
- `prototype/` leaves the main branch for a throwaway branch.
