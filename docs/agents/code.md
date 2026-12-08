# Writing Rust

How tarnish's Rust is shaped. `AGENTS.md` still applies; this adds what only matters when editing code.

## Size

Get small by expressing each invariant once, through types, derives and macros, rather than through clever compression or generic machinery built for features that don't exist yet.

## Name your shapes

Data gets a named type, so it can be documented, passed around and given methods, and a reader sees what each part means where it's used: `program.argv`, not `program.1`.

- An enum variant carries a named type: `Command::Program(Program)`, with `Program` its own struct, rather than a row of fields written inline in the variant.
- A struct's fields have names. What the type doesn't already say goes in a doc comment on the field:

  ```rust
  pub struct Program {
      /// Always contains a `/`, so std runs this file instead of searching `PATH` again.
      path: PathBuf,
      /// As typed: `argv[0]` is the command the user wrote.
      argv: Vec1<String>,
  }
  ```

- A tuple struct wraps a single value that keeps a rule of its own, behind the one constructor that checks it.
- A function that returns more than one value returns a named struct. A tuple from std, like `split_first`, is fine to take apart on the spot.
- Reuse a named shape instead of restating its fields somewhere else.

## Say what things mean

A default, an override or a special case gets its own name in the type, rather than being implied by position, absence or a bare flag. A bare `cd` is `CdTarget::Home` and a bare `exit` is `ExitWith::LastStatus`, not a `None`. Clippy refuses bools in struct fields and function arguments for the same reason; a value that really is yes or no gets an `#[expect]` whose reason says so.

## Comments

A comment says what the code can't. A type or public function whose name doesn't already say what it is gets a one-line doc. A line that would look wrong or arbitrary without its reason, like reading piped input one byte at a time, gets that reason in a line or two. Why a behavior was chosen, with its requirement ids and how other shells compare, lives in the openspec papers and specs, so the code leaves those out.

## Errors and results

Construct errors with `err!(Code, "...")`. The code decides the exit status.

Write output with `writeln!` and turn a failed write into an `AppError`. `println!` panics when stdout is a closed pipe, which is why clippy's `print_stdout` refuses it.

Discard a result you don't need with `.ok()`, not `let _ =`. Use `expect("why it holds")`, not `unwrap()`.

Suppress a lint with `#[expect(..., reason = "...")]`, never `#[allow]`, so a suppression that stops applying surfaces. Clippy checks these through `let_underscore_untyped`, `unwrap_used`, `allow_attributes` and `allow_attributes_without_reason`.

## Unix only

tarnish runs on Unix only, so use `std::os::unix` extensions and `nix` directly, with no `cfg` gates or fallbacks for other platforms.
