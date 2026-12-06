# PROTOTYPE: throwaway, not tarnish

The question: does Shape 2 (revised, A-1) read cleanly as Rust, and does the next feature slot in without reshaping what exists?

```rust
let line: Line = text.parse()?;                              // a winnow grammar inside
let Line::Command(words) = line else { return Ok(Flow::Continue(last)) };
let command = Command::resolve(words)?;                      // builtin, or a program found on PATH
command.run(last)                                            // Result<Flow, AppError>
```

Three crates, one workspace, Ship's lints plus `unsafe_code = "forbid"`, `print_stderr`, `print_stdout`, the bool lints at 0, and `disallowed-methods` for `home_dir`:

- `today/`: the product paper's scope, with A-1's fixes (`access` on `PATH`, a `/` in every path handed to std, `pwd` with `writeln!`).
- `variables/`: `today` plus `$NAME` and `$?`.
- `pipes/`: `today` plus `|` and `> file`.

Run one (each line shows the value of every step while you type):

```sh
cargo run -q -p today
cargo run -q -p variables
cargo run -q -p pipes
```

## What adding variables changed

| File | Change |
|---|---|
| `command.rs` (resolve, run, builtins, PATH) | none |
| `error.rs` | none |
| `main.rs` | +5 lines in `run_line`: expand, then rebuild the `Vec1` |
| `line.rs` | words are `Word`s; a `param` rule for `$NAME` and `$?`; `bare` also stops at `$` |
| `word.rs` | new: `Word(Vec1<Piece>)`, and expansion with splitting |

## What adding `|` and `>` changed

| File | Change |
|---|---|
| `line.rs` | `Line::Pipeline(Vec1<Stage>)`; rules `stage`, `item`, `stdout_to`; `bare` also stops at `|` and `>` |
| `command.rs` | `run` splits into `start` (a builtin runs to the end, a program is spawned) and `Started::wait`; builtins write to an `Output`; resolve, the builtins' arguments and the `PATH` search: none |
| `pipeline.rs` | new: wires the pipes, opens `> file`, starts every stage, waits for all |
| `error.rs` | `report` moves here from `main.rs` |
| `main.rs` | `run_line` hands the stages to `pipeline::run` |

## Findings

- `run` returns `Result<Flow, AppError>`, and `run_line` holds the `?`s (A-1).
- The lexer has to read `$` itself: remembering only "this was quoted" can't tell `"$X"` from `"\$X"`.
- With winnow, every grammar rule returns one value, so `"..."` became one piece holding what's inside (`Piece::DoubleQuoted(Vec<Quoted>)`). Whether `$X` splits now follows from where it sits, not from a `split: bool` beside it.
- Both features make "no words" a normal case (`$EMPTY`, `> file` alone), so the `Vec1` check moves from the parser to just before `resolve`. `resolve` itself keeps taking `Vec1<String>`.
- A pipeline can fail in several stages and still run the rest, as in bash (`nosuch | echo hi` prints the error and `hi`). So errors can't all travel up one `Result`: every stage but the last is reported where it's waited for, and `report` became a shared function.
- `exit` in a pipeline is only that stage's status, as in bash.
- Open for later: `cd /tmp | cat` changes tarnish's folder. bash runs each stage of a pipeline in a child, so `cd` there changes nothing; zsh runs the last stage in the shell itself. A builtin that writes more than a pipe holds before the next stage starts would block; today's builtins write one line.
- Not checked: Ctrl-C during a pipeline (needs a pseudo-terminal).
- winnow rough edge: `try_map(Word::try_from)` needs the collected type written out, because `repeat` can collect into several types.
