# add-interactive-shell: architecture

Status: Locked on 2026-12-05 (Plannotator, "LGTM"), amended through A-8.

## Summary

```diff
-let line: Line = text.parse()?;                      // quoting and words; the lexer lives inside
-let Line::Command(cmd) = line else { continue };     // a blank line runs nothing
-let cmd: Command = cmd.resolve()?;                   // a builtin, or a program found on PATH
-match cmd.run(last) {                                // the only step with side effects
-    Flow::Continue(status) => last = status,
-    Flow::Exit(status) => std::process::exit(status.into()),
-}
-// every `?` above lands in one place: eprintln!("tarnish: {e}"); last = e.code().status();
+fn run_line(text: &str, last: u8) -> Result<Flow, AppError> {
+    let line: Line = text.parse()?;                  // quoting and words; a winnow grammar inside
+    let Line::Command(words) = line else {
+        return Ok(Flow::Continue(last));             // a blank line runs nothing
+    };
+    let command = Command::resolve(words)?;          // a builtin, or a program found on PATH
+    command.run(last)                                // the only step with side effects
+}
+// the main loop matches once: Continue(status) sets the last status, Exit(status) ends tarnish,
+// and an error prints "tarnish: {e}" and sets the last status to e.code().status()
```

Revised by A-1.

A line is split into words first, then given a meaning, then run. bash only decides what a word means once its value is final, and tarnish puts its boundary in the same place, so variables and pipes each have one obvious place to go later.

## Context and constraints

No code exists yet. The constraints come from the locked product paper, `AGENTS.md`, Ship (the nearest Rust code Cyan wrote), and probes run on 2026-12-05 with rustc 1.100.0, edition 2024, on macOS.

From the product paper (`design/product.md`):

- Two input sources: a terminal, with a prompt and line editing (`:243`, FR-001), or a pipe, with neither (`:244`, FR-002). (A-7) A terminal means stdin and stderr both are, as POSIX `sh` defines an interactive shell.
- (A-2) From a pipe, tarnish reads no further than the line it is about to run, so a program it starts reads the lines after it (FR-002, product A-1).
- `|`, `$` and the like are plain text (`:254`, FR-009).
- Builtins win over `PATH`, a `/` in the command skips `PATH`, and the `PATH` search skips files that aren't executable (`:260` to `:262`).
- A program gets the command as typed for its own name, argv[0] (`:263`, FR-015).
- The statuses 127 and 126 and their wording (`:265`, FR-017).
- `cd` keeps `PWD` right for programs; an unset `HOME` is an error (`:269`, `:270`).
- Ctrl-C at the prompt and Ctrl-C while a program runs (`:279`, `:280`).
- One error format, `tarnish: ...` on stderr (`:284`, FR-027).
- A permanent CI smoke script pipes the P1 scenarios through the binary (`:307`, U-7).

From `AGENTS.md`:

- Types leave room for the next features without placeholders (`AGENTS.md:5`).
- tarnish owns the grammar, the `PATH` search, running programs and the builtins, and rents the rest (`:9`).
- An io error gets its context attached before it travels (`:19`).
- Permanent tests: the lexer and parser, plus the CI smoke script (`:23`).

From Ship:

- Edition 2024 (`ship/Cargo.toml:7`), workspace lints (`:68` to `:81`), and a pinned toolchain (`ship/rust-toolchain.toml:2`).
- One `AppError` carrying an `ErrorCode`, built with `err!` (`ship/crates/ship-core/src/error.rs:25`, `:74`, `:288`).
- A default gets its own name instead of hiding in an absence (`ship/docs/agents/code.md:21`).

Facts checked by probe:

| Fact | What it forces |
|---|---|
| A parent that ignores SIGINT passes that on to the program it starts: `sleep 3` ran to the end. A parent that catches SIGINT doesn't: `sleep` died at once. | tarnish catches Ctrl-C and never ignores it |
| ~~rustyline installs its own SIGINT handler only while reading a line, then puts the previous one back (`rustyline-19.0.0/src/tty/unix.rs:1491`, `:1327`, `:1346`)~~ (A-8) | ~~tarnish needs its own handler for the time a program runs, and the two don't clash~~ (A-8) |
| rustyline reports Ctrl-C and Ctrl-D as `ReadlineError::Interrupted` and `ReadlineError::Eof` (`src/error.rs:17`, `:19`), and `DefaultEditor` keeps history in memory unless told to save it (`src/lib.rs:609`) | FR-001, FR-023 and FR-025 come with the crate |
| `std::env::set_var` is `unsafe` in edition 2024 (error E0133) | `PWD` is handed to each program, never set on tarnish itself |
| `std::env::home_dir()` returns the home from the password file when `HOME` is unset | `HOME` is read with `std::env::var_os`, so FR-019's "HOME not set" can happen |
| `io::Error` prints as `No such file or directory (os error 2)` | the OS's wording comes from `nix::errno::Errno::desc` (`nix-0.32.0/src/errno.rs:107`); nix is already in the build through rustyline (`rustyline-19.0.0/Cargo.toml:193`) |
| Spawning a directory fails with `PermissionDenied` | "is a directory" (FR-017) needs its own check before spawning |
| std's `io::stdin()` reads through a `BufReader` (`library/std/src/io/stdio.rs:366`). In the prototype, `sh -c 'read x; echo got:$x'` printed `got:` and the next line ran as a command (A-2) | piped input is read through tarnish's own handle on stdin, one byte at a time |
| `std::process::exit(300)` ends with status 44 | the OS keeps the low 8 bits, so a `u8` status is the whole story |
| In bash and dash, `X=exit; $X 7` exits with 7, while `X="\|"` stays text and `X=if` is "command not found" | structure is settled while parsing; what a word means is settled once its value is final |
| In bash and dash, an unquoted `$X` holding `a b` becomes two words, `"$X"` stays one, and `$EMPTY` alone runs nothing with status 0 (A-1) | expansion sits between parsing and `resolve` and can change how many words there are, so `resolve` takes the finished words |
| std's `Command::new` searches `PATH` itself when the path has no `/`: with `PATH` unset, a found `./date` ran `/bin/date` (A-1) | `resolve` hands `run` a path that contains a `/` |
| A file with only another user's execute bit (mode `0001`) passes a mode-bit check but can't be run; bash skips it and runs the next match (A-1) | the `PATH` search asks the OS with `access` |
| (A-7) An empty pipe in nonblocking mode answers a read with `WouldBlock`. Whoever started tarnish can leave it that way, and so can a program it ran, since the program's stdin and tarnish's duplicate share one set of flags. bash and dash switch it back to blocking and read again. | `Input::Pipe` clears `O_NONBLOCK` when a read comes back `WouldBlock`, then reads again |
| (A-8) Built with its `signal-hook` feature, rustyline registers only SIGWINCH, through signal-hook, and leaves SIGINT alone (`rustyline-19.0.0/src/tty/unix.rs:1309`). Without it, it swaps in its own SIGINT handler while reading a line and puts the previous one back (`:1327`, `:1346`). | rustyline is built with `signal-hook`, so tarnish and rustyline share one signal library and tarnish's handlers stay in place while a line is read |
| (A-8) ctrlc catches SIGINT, and its `termination` feature adds SIGTERM and SIGHUP (`ctrlc-3.5.3/src/platform/unix/mod.rs:98`); nothing in it catches SIGQUIT. SIGHUP is the signal a shell should still end at when its terminal closes. | ctrlc can't hold POSIX's rule for an interactive shell |
| (A-8) Without its `buffer-redux` feature, rustyline drops keys typed while a program runs: with `echo one` and `echo two` typed during `sleep 1`, only the first ran. With it, both ran, as in bash, zsh and dash. | rustyline is built with `buffer-redux` |
| (A-8) With bracketed paste on, rustyline's default, two pasted lines came back as one line with a newline inside it. With it off, they arrive as typed and run in turn, as in bash 3.2 and dash. | bracketed paste is off |
| (A-8) `Behavior::PreferTerm` reads and draws through its own open of `/dev/tty` (`tty/unix.rs:1400`), a separate open file from stdin, so it never sees a nonblocking flag a program left on stdin, and the next program got "try again". bash, zsh and dash all handed it a blocking stdin. | `Input` clears `O_NONBLOCK` on stdin before every line, at a terminal too |
| (A-7) std's `Command` starts programs with `posix_spawnp`. On macOS that falls back to `sh` for a script without `#!`, and plain `posix_spawn` fails with `Exec format error`; glibc's `posix_spawnp` doesn't fall back | `Program::run` itself runs the file with `/bin/sh` when starting it fails with `ENOEXEC` |

## Candidate shapes

All three keep the layering decided on 2026-12-04 (lex, parse, run) and share everything under Structure except the boxes between `Line` and `run`. They differ in where a line gets its meaning.

### Shape 1: the parser decides what a line means

The parser produces the typed command directly. It's the fewest types. It breaks on the first variable: in `exit $CODE` the number isn't known while parsing, and the probe shows even the command word can come from a variable. So the builtin types would have to move out of the parser, and parse and run both change. Backing out is moot, since it's already the smallest.

```rust
impl FromStr for Line { type Err = AppError; }                  // Line::Blank | Line::Command(Command)
enum Command {
    Builtin(Builtin),                                            // `exit abc` fails while parsing
    External { name: String, args: Vec<String> },                // PATH searched inside run
}
impl Command { fn run(self, last: u8) -> Flow }                 // searches PATH, then spawns
```

### Shape 2: structure first, then meaning

The parser produces only structure: a command and its words. A separate `resolve` step decides what the words mean: which builtin, with its arguments parsed, or which file on `PATH`. A `Program` can only be built by `resolve`, so `run` never sees a name it has to look up. ~~Variables would add an expansion step between `parse` and `resolve`, and on that day the lexer starts keeping track of what was quoted.~~ (A-1) Variables would add an expansion step between `parse` and `resolve`; on that day the lexer reads `$` itself, and its words become pieces of text and variables. Backing out means folding `resolve` into the parser, which gives Shape 1.

```diff
-impl FromStr for Line { type Err = AppError; }                  // Line::Blank | Line::Command(SimpleCommand)
-struct SimpleCommand { words: Vec1<String> }                     // structure only
-impl SimpleCommand { fn resolve(self) -> Result<Command, AppError> }
+impl FromStr for Line { type Err = AppError; }                  // Line::Blank | Line::Command(Vec1<String>)
 enum Command { Builtin(Builtin), Program(Program) }
+impl Command { fn resolve(words: Vec1<String>) -> Result<Command, AppError> }   // like File::open
 enum Builtin { Cd(CdTarget), Pwd, Exit(ExitWith) }
 struct Program { path: PathBuf, argv: Vec1<String> }             // fields private; only resolve builds one
-impl Command { fn run(self, last: u8) -> Flow }                 // side effects only
+impl Command { fn run(self, last: u8) -> Result<Flow, AppError> }   // side effects only; cd and spawning can fail
```

Revised by A-1: `SimpleCommand` only wrapped the words and added nothing, and `resolve` takes the finished words so expansion can sit in front of it later.

### Shape 3: Shape 2 plus an expansion step now

The lexer keeps which pieces of a word were quoted, and an `expand` step joins them before `resolve`. Every later feature then changes exactly one step. But today nothing reads `quoted`, so the type describes something a word can't do yet. (A-1) The prototype showed `quoted: bool` wouldn't be enough anyway: it can't tell `"$X"` from `"\$X"`.

```rust
struct Word(Vec1<Piece>);
struct Piece { text: String, quoted: bool }                      // nothing reads `quoted` yet
impl SimpleCommand { fn expand(self) -> Argv }                   // today: joins the pieces
// resolve and run as in Shape 2
```

| | Adding pipes or redirects | Adding variables, wildcards or `~` | Backing out |
|---|---|---|---|
| 1 | commands get wrapped in a pipeline; builtins need redirects too, so `Command` is reshaped | the builtin types move out of the parser; parse and run change | already the smallest |
| 2 | the parser builds a pipeline; `resolve` runs per command; (A-1) `run` splits starting a program from waiting for it, and builtins write to an output they're given | a new expansion step; ~~the lexer keeps quote info~~ (A-1) the lexer reads `$` and emits words made of pieces | fold `resolve` into the parser |
| 3 | same as Shape 2 | only the expansion step changes | drop `Piece` |

Shapes 2 and 3 make the deeper pit: a program that wasn't found can't reach `run`, and builtin arguments are parsed once, into types that name what they mean.

## Decision

**Shape 2.** What matters most is that the next feature changes one or two boxes while every line of today's code does something today. Shape 1 breaks on the first variable, because a shell decides what a command means after expansion; Shape 3 stores quoting that nothing reads yet.

## Structure

```text
                 ┌───────────────────────── main loop ──────────────────────────┐
                 │ owns: Input, the last status                                  │
                 │                                                               │
 terminal ─┐     │   Input ──Read──▶ Line ──────words──────▶ resolve ──Command──▶ run ──Flow
 or pipe ──┴────▶│     │              (FromStr)                 │                   │
                 │     │ prompt        │                      │ PATH search       │ spawns, waits
                 │     │ (derived)     └──────────── AppError ┴───────────────────┘
                 │     │                                     │
                 │     └─────────────── report: "tarnish: {e}" on stderr, last = status
                 └───────────────────────────────────────────────────────────────┘

 signal guard: (A-8) installed by Input::open when stdin and stderr are terminals, for the whole process
```

| Box | Owns |
|---|---|
| main loop | the `Input` and the last status, the only state tarnish stores. It is the one place errors are printed and the one place that ends the process. (A-6) After printing an error it asks `Input` whether that error ends tarnish. |
| `Input` | stdin. `Terminal` holds rustyline's editor and this session's history; ~~`Pipe` holds plain lines.~~ (A-2) `Pipe` holds its own handle on stdin and reads it one byte at a time up to each newline, so a program it starts reads from right after its line. Hands back a line, Ctrl-C at the prompt, or the end of input. (A-6) A failed read is an error, not the end of input. (A-7) `Terminal` only when stdin and stderr are both terminals. A pipe left in nonblocking mode that answers "try again" hasn't failed: `Pipe` switches it back to blocking and reads again. `Input` also says which errors end tarnish, because POSIX 2.8.1 decides that by whether the shell is interactive: input that can't be read ends any shell, and a script, which is what piped input is, also ends at a line that doesn't parse and at a failed `exit`. (A-8) Before every line it switches stdin back to blocking, at a terminal too, as POSIX `sh` requires. Picking `Terminal` also installs the signal guard, since POSIX decides that by whether the shell is interactive too. |
| prompt | nothing. Built fresh before each read from the current folder, `HOME` and the last status. |
| `Line` | the quoting rules. ~~A private lexer turns text into words; the parser turns words into structure.~~ (A-1) A private winnow grammar, one named parser per rule, turns text into words. Pure: no files, no environment. |
| `resolve` | what words mean: builtin recognition, each builtin's arguments (`CdTarget`, `ExitWith`, each `TryFrom<&[String]>`), the `PATH` search, and the not-found, permission and directory checks. Reads the filesystem; changes nothing. (A-1) It asks the OS with `access` whether the user may run each `PATH` match, keeps searching past the ones they can't, and hands `run` a path that contains a `/`. |
| `run` | the side effects: changing folder, printing it, starting a program and waiting for it. (A-7) A file the OS won't start because it doesn't know the format runs with `/bin/sh`, as POSIX 2.9.1.6 requires. The running program belongs to `run` only while it waits. `PWD` is handed to each program from the current folder at that moment. |
| `AppError` | one error type for the whole program: an `ErrorCode` that maps to the status, and the message after `tarnish: `. |
| signal guard | ~~a handler that does nothing, so tarnish survives Ctrl-C while the program it started gets the default action.~~ (A-8) handlers that do nothing for SIGINT, SIGQUIT and SIGTERM, installed only when tarnish is interactive, so it survives them as POSIX `sh` requires while the program it started gets the default action. From a pipe there is no guard, and each signal takes its default action. |

## Invariants

| Invariant | Held by |
|---|---|
| a command has at least one word | type: `Vec1` in `Line::Command` and `Program` |
| a blank line runs nothing | type: `Line::Blank` |
| `run` never meets a program that wasn't found | type: `Program`'s fields are private and only `resolve` builds one |
| builtin arguments are valid before anything runs | type: `CdTarget` and `ExitWith` come out of `TryFrom`; a bare `cd` or `exit` is `CdTarget::Home` or `ExitWith::LastStatus`, never a `None` |
| every io error carries what tarnish was doing and the path | type: `AppError` has no `From<io::Error>`, so `?` on an io result won't compile until the context is attached. The wording itself is `unenforced`. |
| every error is printed once, with the prefix, on stderr | ~~lint: clippy's `print_stderr`, with a single `#[expect]` at the report in the main loop~~ (A-3) lint: clippy's `print_stderr` refuses `eprintln!` and `disallowed-methods` refuses `std::io::stderr`, ~~with a single `#[expect]` at the report in the main loop~~ (A-8) with an `#[expect]` and its reason at each of its three uses: the report in the main loop, Ctrl-D's `exit`, and the check whether stderr is a terminal. A write that fails is skipped and tarnish keeps going. |
| the last status has one writer | boundary: only the main loop holds it; ~~`run` returns a `Flow` instead of writing it~~ (A-1) `run_line` returns `Result<Flow, AppError>` instead of writing it |
| the current folder and `PWD` are never stored | derived: asked from the OS each time; `PWD` is set per program with `Command::env` |
| `HOME` unset stays unset | lint: `clippy.toml` `disallowed-methods` refuses `std::env::home_dir`, naming `std::env::var_os("HOME")` |
| tarnish has no `unsafe` code | lint: `unsafe_code = "forbid"`. That also refuses `set_var`, which is `unsafe` in edition 2024. |
| a bool never stands in for a missing type | lint: `struct_excessive_bools` and `fn_params_excessive_bools` with `max-struct-bools = 0` and `max-fn-params-bools = 0` in `clippy.toml`. A real yes/no gets an `#[expect]` with its reason. Bools in local variables and enum variants are `unenforced`. |
| writing output can fail without a panic | lint: clippy's `print_stdout` refuses `println!`, so `pwd` writes with `writeln!` and its error becomes an `AppError` |
| (A-6) piped input ends where POSIX ends a script | boundary: `Input` is the one place that says which errors end tarnish, and the main loop asks it after each error. Which `ErrorCode` an error gets is `unenforced`. |
| (A-2) tarnish never reads past the line it runs | lint: `clippy.toml` `disallowed-methods` refuses `std::io::Stdin::lock`, `lines` and `read_line`, naming `Input::Pipe`. Reading through `Stdin`'s `Read` impl is `unenforced`, covered by the P1 scenario in the smoke script. |
| tarnish survives Ctrl-C ~~and the program doesn't~~ (A-8), Ctrl-\ and SIGTERM at a terminal, and the program doesn't | ~~startup: the guard is installed before the first read.~~ (A-8) boundary: `Input::open` installs the guard when it picks `Terminal`, before the first read. Switching it to ignoring the signals would break FR-026, and nothing stops that change: `unenforced`, covered by a pseudo-terminal check. |

## Key decisions

1. **Shape 2.** Rejected: Shape 1 (breaks on variables) and Shape 3 (stores quoting nothing reads).
2. **Rust's own vocabulary for each step.** `Line` is `FromStr`, with ~~the lexer as a private iterator~~ (A-1) a private winnow grammar inside it. Builtin arguments are `TryFrom<&[String]>`. ~~`resolve` and `run` are methods, because they touch the filesystem and the process.~~ (A-1) `Command::resolve(words)` builds a `Command` the way `File::open` builds a `File`, and `run` is a method; both touch the filesystem or the process. Rejected: free functions `lex`, `parse`, `resolve`, `run`.
3. ~~**A hand-written lexer.** The quoting rules are a few cases plus backslashes, and it's the code a reviewer reads most closely. Rejected: `nom`, which adds a parser vocabulary bigger than the grammar.~~ (A-1) **winnow for the lexer.** Each grammar rule is a named parser function (`words`, `word`, `single_quoted`, ...), so the code reads as the grammar, and a later feature such as `$NAME` is one more rule in `word`'s `alt`. winnow is one crate with no dependencies of its own, and its own guide recommends it for formats that will grow (`winnow-1.0.5/src/_topic/why.rs`). In the prototype it matched the hand-written lexer on 20 tricky lines. Rejected: a hand-written loop over characters (it hid the rules in `peek` and `next` calls and a `started` flag) and `nom`, which winnow forked from; winnow keeps the fundamentals in one crate where nom leans on add-ons such as `nom-supreme` (`why.rs`).
4. **One `AppError` with an `ErrorCode`, built with a small `err!(Code, "fmt", args)`.** Every error ends the same way, printed and turned into a status, so nothing would match on separate types. ~~The codes: `Failed` 1, `Usage` 2, `CannotRun` 126, `NotFound` 127.~~ (A-6) The codes: `Failed` 1, `ExitTooMany` 1, `Usage` 2, `CannotRun` 126, `NotFound` 127, `Unreadable` 128. `exit 1 2` gets a code of its own because it sets 1 like `Failed` but ends piped input like `Usage`. Rejected: an error type per step (only adds conversions), `anyhow` and `thiserror` (Ship's pattern is owned and small).
5. **rustyline for line editing.** Rejected: reedline (larger, built for nushell), a hand-written raw-mode editor (thousands of lines beside the point), and plain `read_line` (fails FR-001). (A-8) Built with `buffer-redux`, which keeps keys typed ahead, and with bracketed paste off, so pasted lines run in turn. History keeps 500 lines, repeats included, as bash does.
6. ~~**ctrlc for the Ctrl-C guard.** Rejected: ignoring SIGINT (the program inherits the ignore), calling `sigaction` through nix or libc (`unsafe`), and signal-hook's `flag::register` (needs a flag nothing reads).~~ (A-8) **signal-hook's `flag::register` for the signal guard,** on SIGINT, SIGQUIT and SIGTERM, raising a static flag that nothing reads: having a handler is the point. rustyline's own `signal-hook` feature makes it share the crate and leave SIGINT alone. Rejected: ctrlc (no SIGQUIT, and its `termination` feature catches SIGHUP), ignoring the signals (the program inherits the ignore), calling `sigaction` through nix or libc (`unsafe`), and signal-hook's iterator (a thread that drains signals nothing acts on).
7. **The OS's wording from `nix::errno::Errno::desc`,** pinned to the nix version rustyline already uses. Rejected: `io::Error`'s own text (adds `(os error N)`), a hand-written table (drifts from the OS and misses cases), and `libc::strerror` (`unsafe`). (A-7) `desc` is nix's own table. It matches the C library on the errors tarnish's messages show most (`No such file or directory`, `Permission denied`, `Not a directory`, `Is a directory`) but not on every rare one: it says `Try again` and `Bad file number` where macOS says `Resource temporarily unavailable` and `Bad file descriptor`. So the promise is the error's standard short description, not the OS's exact text.
8. **`PWD` handed to each program with `Command::env`.** Rejected: `std::env::set_var` (`unsafe` in edition 2024, and it stores what can be derived).
9. **`HOME` read with `std::env::var_os`.** Rejected: `std::env::home_dir` (falls back to the password file).
10. **The `PATH` search written in tarnish,** with `std::env::split_paths` and file metadata, (A-1) plus `nix::unistd::access` to ask whether this user may run each match. Rejected: the `which` crate (`AGENTS.md:9` counts this as tarnish's own).
11. **`Input` as an enum of two sources.** Rejected: a trait. The two sources are known and fixed, so dynamic dispatch would buy nothing.
12. **Ship's lints and a pinned toolchain,** plus five that hold this paper's invariants: `unsafe_code = "forbid"`, clippy's `print_stderr` and `print_stdout`, `disallowed-methods` for `std::env::home_dir`, and `struct_excessive_bools` with `fn_params_excessive_bools` at a limit of 0. The toolchain is pinned to 1.100.0. Rejected: rules in prose only, and the bool lints for Ship too, where they flag about ten real yes/no settings. (A-3) `disallowed-methods` also refuses `std::io::stderr`, so the report writes with `writeln!` instead of `eprintln!`, which panics when stderr is a pipe nobody reads.
13. (A-2) **Piped input read one byte at a time** from a duplicate of stdin (`as_fd().try_clone_to_owned()`, made into a `File`), stopping at each newline. The duplicate shares its read position with the stdin each program inherits, so the program starts right after tarnish's line. Rejected: `io::stdin().lines()` (its buffer reads ahead), reading a block and seeking back (a pipe can't seek), and wrapping fd 0 in a `File` directly (`unsafe`). (A-7) A read that comes back `WouldBlock` clears `O_NONBLOCK` with `nix::fcntl` and reads again, as bash and dash do. Clearing it once at start wouldn't be enough, because a program tarnish runs can set it again. (A-8) `Input::read` also clears it on stdin before every line, at a terminal too, as POSIX `sh` requires: rustyline reads through its own open of `/dev/tty`, so a flag left on stdin would only show up in the next program.

## Risks and unknowns

- ~~**rustyline's signal handling.** Decision 6 relies on rustyline putting the previous SIGINT handler back after each read (`tty/unix.rs:1346`). A rustyline upgrade could change that, and the CI smoke script can't see it, because a pipe has no terminal. A pseudo-terminal check covers it at build time.~~ (A-8) Gone: built with `signal-hook`, rustyline leaves SIGINT alone.
- (A-8) **rustyline's rough edges.** A key pressed between rustyline's cursor-position question and the terminal's answer is read in place of the answer and lost (`tty/unix.rs:1196`). `PreferTerm` reads and draws on `/dev/tty`, so when stdin or stderr is a different terminal, the prompt doesn't follow them. On macOS rustyline waits on `/dev/tty` with `select`, which panics when the file number is past 1024, so tarnish started with more than 1024 files open exits with 101. A line typed ahead for a program goes to tarnish instead (product Non-goals). Each is rustyline's to fix, and the README lists them.
- **nix's version.** ~~`Errno::desc` was read in nix 0.32's source; rustyline 19 asks for nix 0.31.2. The program paper pins tarnish to the version the lockfile resolves and confirms `desc` there.~~ (A-1) Settled: tarnish's own nix and rustyline's resolve to 0.31.4, which has `Errno::desc` (`src/errno.rs:107`). ~~ctrlc 3.5.3 brings nix 0.32.0 on its own, so the build compiles two nix versions either way; pinning tarnish to 0.32 would only move the duplicate to rustyline's copy.~~ (A-8) ctrlc is gone, and with it the second nix.
- ~~**"Executable" means the mode bits.** The `PATH` search reads the execute bits, so a file executable only by another user counts as a match. Spawning it then fails with permission denied, which is still 126, as FR-017 asks.~~ (A-1) **Who may run a file.** Reading the mode bits was wrong: a sole non-executable match gave 127 instead of U-1's full path and 126, and a file only another user can run blocked a later match FR-014 says should run. The search asks the OS with `access` instead, skips files this user can't run, and remembers the first one for the 126 message.
- ~~**The cost Shape 2 leaves for later.** When variables arrive, the lexer's output changes from plain strings to words that remember quoting. That change stays inside the lexer and the new expansion step.~~ (A-1) **The cost Shape 2 leaves for later.** When variables arrive, `Line::Command` holds words made of pieces instead of strings, the lexer reads `$` itself, and a new expansion step turns each word into zero or more arguments before `resolve`. `resolve` and `run` stay as they are; the prototype's `variables` crate changed neither. `$PWD` will need a value tarnish owns, because tarnish never sets its own environment.
- **Pipes and redirects change `run` too.** (A-1) Starting a program and waiting for it become two steps, so a pipeline can start every stage before waiting, and builtins write to an output they're given instead of stdout.
- **One read per byte on piped input.** (A-2) bash reads a pipe the same way. The scripts tarnish gets are a few lines, so the extra reads don't show.
- **Builtins inside pipelines.** bash runs a builtin in a pipeline in a separate process. That choice belongs to the pipes feature and is out of scope here.

## Amendments

### A-8 (2026-12-07): slice 4's review fixes

Follows product A-8. The signal guard moves from ctrlc to signal-hook, adds SIGQUIT and SIGTERM, and is installed by `Input::open` only when tarnish is interactive. rustyline is built with its `buffer-redux` and `signal-hook` features, with bracketed paste off and bash's history settings. `Input::read` clears `O_NONBLOCK` on stdin before every line. Approved in chat: "sounds good! make those fixes!". Renamed: Ctrl-C guard → signal guard. Touches the facts table, Structure (`Input`, the guard), Invariants, decisions 5, 6 and 13, and Risks.

### A-7 (2026-12-07): the final review's fixes

Follows product A-7. `Input::Pipe` switches a pipe left nonblocking back to blocking, `run` hands a file the OS won't start to `/bin/sh`, and only stdin and stderr both being terminals makes tarnish interactive. Decision 7's promise is narrowed to nix's standard descriptions. Approved in chat: "sunds good. go for it". Touches Context, the facts table, Structure (`Input`, `run`), and decisions 7 and 13.

### A-6 (2026-12-06): POSIX first

Follows product A-6. POSIX 2.8.1 ends a non-interactive shell at a syntax error or a failed special builtin, and any shell at input it can't read, so the main loop now asks `Input` after each error whether to stop, and a failed read is an error with code `Unreadable` (128) instead of the end of input. `exit 1 2` sets 1 and ends piped input, which no existing code did, so it gets `ExitTooMany`. Approved in chat: "yep i agree with all of those". Touches Structure (main loop, `Input`), Invariants and decision 4.

### A-3 (2026-12-06): a failed write to stderr doesn't stop tarnish

The slice 1 review found that `eprintln!` panics when stderr is a pipe nobody reads, so tarnish died with status 101 on its next error. Probed: bash and zsh skip the failed write and keep going, dash dies of SIGPIPE. The report now writes with `writeln!` and skips a failed write, and `disallowed-methods` refuses `std::io::stderr` outside it, so the one-place rule stays held by a lint. Approved in chat: "sounds good with your thing. i agree with your uestion!". Touches the printing invariant and decision 12.

### A-2 (2026-12-05): a program can read the rest of a piped script

Follows product A-1. `Input::Pipe` reads stdin one byte at a time through its own handle instead of std's buffered lines, and a `disallowed-methods` entry keeps the buffered readers out (it fired on the prototype's `io::stdin().lines()`). Approved in chat: "perfect, then we do bash/zsh method". Touches Context, the facts table, Structure (`Input`), Invariants, Key decisions (new 13) and Risks.

### A-1 (2026-12-05): revisions from the prototype and its audit, and winnow for the lexer

A throwaway prototype of Shape 2 and a read-only audit of it showed where the paper was wrong. `resolve` takes the finished words, `run` returns a `Result`, `run_line` holds the `?`s, the `PATH` search asks the OS with `access` and hands std a path with a `/`, and pipes and variables each change more than the paper said. A winnow lexer matched the hand-written one on 20 tricky lines and reads as the grammar, so it replaces decision 3. Approved in chat: the revised shape is "much cleaner than the previous idea/architecture", and "go for it" for this amendment with winnow. Renamed: `SimpleCommand` → `Line::Command(Vec1<String>)`. Touches the Summary, the facts table, Shapes 2 and 3, the comparison table, Structure, Invariants, decisions 2, 3 and 10, and Risks.
