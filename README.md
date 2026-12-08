<!--
Scope: a reviewer reading tarnish cold: what it is, what works and what isn't built, how to run it, how it's designed and what comes next.
Not here: every behavior and how it compares with bash (the specs), and the reasoning behind each choice (the design papers).
-->

# tarnish

A small shell in Rust that runs any program on your `PATH` and has `cd`, `pwd` and `exit` built in. It follows POSIX, and where POSIX leaves it up to the shell, it does what bash does.

```text
~/Documents/projects/tarnish $ echo "two  spaces" 'single quoted' a"b c"d
two  spaces single quoted ab cd
~/Documents/projects/tarnish $ cd /tmp
/private/tmp $ nosuchcmd --flag
tarnish: nosuchcmd: command not found
/private/tmp [127] $ ls | wc
ls: |: No such file or directory
ls: wc: No such file or directory
/private/tmp [1] $ sleep 30
^C
/private/tmp [130] $ cd
~ $ exit 3
```

## What works today

- **Programs on your `PATH`**, with POSIX's 127 for a missing command and 126 for one that can't run.
- **bash's quoting rules**, checked against bash with a few thousand random lines.
- **`cd`, `pwd` and `exit`**, which win over programs with the same name, like in bash.
- **A prompt, editing and history** at a terminal, where Ctrl-C stops the program instead of tarnish.
- **Scripts from a pipe**, read one line at a time so a program like `head` can read the rest.
- **Errors that say which file**, like `tarnish: cd: /nope: No such file or directory`.

The [specs](openspec/changes/add-interactive-shell/specs/) have every behavior and how it compares with bash, and the [design papers](openspec/changes/add-interactive-shell/design/) have the reasons.

rustyline does the line editing, since I'd use a crate for that in any real project, and it has a few rough edges. A line typed ahead for `head` goes to tarnish instead, a key pressed as the prompt appears can get lost, the prompt always uses the terminal tarnish started from, and on a Mac more than 1,024 open files crash it.

## Building and running

```sh
cargo run      # a prompt at your terminal
cargo test     # the quoting tests, plus scripts piped through the real binary
```

CI runs the tests, clippy and rustfmt on Linux and macOS. It has no terminal, so I tested the prompt and keys through a pseudo-terminal.

## How it's designed

Every line goes through three steps, in `run_line` in `src/main.rs`.

```rust
let line: Line = text.parse()?;
let Line::Command(words) = line else {
    return Ok(Flow::Continue(last));
};
let command = Command::resolve(words)?;
command.run(last)
```

`Line` (`src/line.rs`) only knows about quoting, so `cd` is still just a word. `Command::resolve` (`src/command.rs`) decides if it's a builtin or a program on `PATH`, and only `run` changes anything. bash decides what a command is after it expands variables (`X=exit; $X 7` exits with 7), so variables can slot in between parsing and resolving later. I tried that and pipes on a throwaway [prototype](https://github.com/Cyanistic/tarnish/tree/prototype/shape-2/prototype) first.

There's one `AppError` (`src/error.rs`), and its `ErrorCode` sets the exit status, since nothing handles one kind of error differently from another. It has no `From<io::Error>`, so a bare `?` on an io error won't compile until it says what tarnish was doing.

## What I'd add next

`|`, `>`, `$` and the rest are plain text for now, like any character bash gives no meaning to.

- **Variables, command substitution (`$(...)`), `~` and wildcards** go in a new step between `Line` and `resolve`.
- **Pipes and redirects** turn `Line` into a list of commands, and `run` splits into starting and waiting.
- **`;`, `&&` and `||`** join those lists, checking the status in between.
- **Background `&`** skips the wait and keeps a list of jobs.
- **Comments** stop the grammar at a `#` that starts a word.
