# tarnish

tarnish is a small shell written in Rust. The goal is a shell that runs any program on your `PATH`, has `cd`, `pwd` and `exit` built in, and follows the POSIX shell standard while it does it. Where the standard leaves it up to the shell, tarnish mostly does what bash does, so your bash habits keep working.

You type a line, tarnish splits it into words with bash's quoting rules, and runs it as a program or as one of the builtins. At a terminal you get a prompt, line editing and history, and from a pipe it runs the lines as a script.

## Building and running

You need Rust. The repo pins the toolchain in `rust-toolchain.toml`, so rustup grabs the right version on its own.

```sh
cargo run
```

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

The prompt is the folder you're in, written from `~` when it's inside your home folder, and the last status in brackets when it wasn't 0. Left and right move around the line, and up and down go through the last 500 lines you typed this session, repeats included, like bash. Nothing gets saved once you quit. Ctrl-C on a half-typed line drops it and leaves the status alone, since nothing ran. Ctrl-C while a program runs goes to the program and not to tarnish, so when `sleep` stops you get the prompt back with `[130]`. Ctrl-D on an empty line prints `exit` and quits with the last status, like bash.

Ctrl-\ and a plain `kill` don't end tarnish either, since POSIX says an interactive shell has to survive them. Like Ctrl-C, Ctrl-\ still reaches the program that's running, so pressing it during `sleep 30` gives you the prompt back with `[131]`. Anything you type while a program runs waits for the next prompt instead of getting lost, and pasting a few lines runs them one after another, like the bash that comes with macOS.

All of that only happens when both stdin and stderr are a terminal, which is how POSIX decides a shell is interactive. Anything else, like a pipe or `2> log.txt`, gets no prompt and no editing, and Ctrl-C stops tarnish along with whatever it's running, same as bash running a script. The prompt and the editing go to the terminal itself and never to stdout, so `cargo run > out.txt` keeps the prompt out of the file, same as bash.

From a pipe it reads the lines as a script:

```sh
cargo build
printf 'echo hello from tarnish\nnosuchcmd\n' | target/debug/tarnish; echo "status $?"
```

```text
hello from tarnish
tarnish: nosuchcmd: command not found
status 127
```

When a command can't run, tarnish tells you why and which file it means, and sets the status POSIX asks for. That's 127 when the command doesn't exist, and 126 when it found it but can't run it, like a file without execute permission or a folder you typed the path of (a folder on your `PATH` just gets skipped). bash agrees on all of that except a path that goes through a file, like `/etc/hosts/x`, where it says 126 even though there's nothing there to run. zsh and dash say 127 like POSIX does, so tarnish goes with 127. A program killed by a signal gives 128 plus the signal number, so `kill -TERM` shows up as 143.

A script without a `#!` line at the top still runs. The OS doesn't know what to do with a file like that, so tarnish hands it to `/bin/sh`, which is what POSIX asks for. bash, zsh and dash all run it too. On a Mac the system already does that on its own, but on Linux the way Rust starts programs doesn't, so tarnish does it itself.

tarnish also never reads past the end of the line it's about to run, so a program it starts can read the rest of the script, same as in bash.

```sh
printf 'head -n 1\nthis line goes to head\n' | target/debug/tarnish
```

```text
this line goes to head
```

If tarnish read ahead like most programs do, `head` would get nothing and tarnish would try to run `this` as a command.

If it can't read its input at all, say you point it at a folder, it tells you and exits with 128. That's what POSIX asks for, even though bash, zsh and dash all just stop without a word.

```sh
target/debug/tarnish < /tmp; echo "status $?"
```

```text
tarnish: reading input: Is a directory
status 128
```

Then there's nonblocking mode, where reading with nothing to read comes back with "try again" instead of waiting. A program can switch it on for its stdin and never switch it back, and since tarnish and every program it starts share that stdin, the next program to read it would fail. So before every line tarnish switches it back off, as POSIX asks, and the next program reads normally, like in bash. If it gets switched on while tarnish is waiting for a line from a pipe, tarnish switches it off again and keeps reading, same as bash and dash.

## Quoting

Quotes and backslashes split a line into words the way bash does.

```sh
target/debug/tarnish <<'EOF'
printf '[%s]' "two  spaces" 'single quoted' a"b c"d '' e\ f "dollar\$"
EOF
```

```text
[two  spaces][single quoted][ab cd][][e f][dollar$]
```

Single quotes keep everything inside exactly as typed. Double quotes do too, except a backslash still works before `"`, `\`, `$` and `` ` ``, same as bash. Outside quotes a backslash makes the next character plain, so `e\ f` is one word. Pieces with nothing between them stick together, which is why `a"b c"d` comes out as `ab cd`.

The one difference is that tarnish has no continuation lines, so every line stands on its own. If a line ends inside a quote, bash would keep reading the next lines looking for the closing quote. tarnish runs nothing and tells you which quote it was, with status 2 like bash, and since a pipe is a script, it stops there like POSIX says a script should. A backslash on its own at the very end of a line just gets dropped, instead of joining the next line on.

```sh
printf '%s\n' "echo 'abc" | target/debug/tarnish; echo "status $?"
```

```text
tarnish: unclosed single quote
status 2
```

Everything else is plain text for now. tarnish doesn't do pipes or variables yet, so `ls | wc` runs `ls` with `|` and `wc` as its two arguments, and `echo $HOME` prints `$HOME`. bash does the same with any character it doesn't give a meaning to, so when pipes or variables show up later, nothing has to be undone first.

The splitting is written with [winnow](https://crates.io/crates/winnow), one small parser per rule, so the code reads pretty much like the rules above. I checked it against bash by generating a few thousand random lines out of `a`, spaces, tabs, quotes and backslashes and running each one through bash and through tarnish. They printed the same thing every time, or both failed with the same status.

## Builtins

`cd`, `pwd` and `exit` are built in, and they win over anything with the same name on your `PATH`, same as in bash.

```sh
printf 'cd /usr\ncd /nope\npwd\nexit 3\n' | target/debug/tarnish; echo "status $?"
```

```text
tarnish: cd: /nope: No such file or directory
/usr
status 3
```

A `cd` that fails leaves you where you were, and `cd` on its own goes to `$HOME`. There's no `~` or `cd -` yet, so `cd ~` looks for a folder that's actually named `~`, which usually isn't there.

`pwd` prints the path the OS hands back, with symlinks resolved. On a Mac `/tmp` is a link to `/private/tmp`, so after `cd /tmp` tarnish prints `/private/tmp` where bash prints `/tmp`. bash keeps its own copy of the path you typed to show you, and tarnish doesn't keep the current folder anywhere, it just asks the OS every time. Same story with `cd /tmp/..`, which ends up in `/private`, the folder above where the link actually points, where bash takes you to `/`.

`exit` ends tarnish with the last status, or with the number you give it wrapped into 0 to 255 like bash does it, so `exit 300` gives 44 and `exit -1` gives 255. The number has to fit in 64 bits, and anything bigger counts as not a number. If the argument isn't a number, bash, zsh and dash all do something different, so tarnish goes with POSIX. It prints bash's error and sets the status to 2 (or 1 for `exit 1 2`). At a terminal it keeps running so you can fix the typo, and in a script it stops right there instead of running the rest with a status nobody meant.

```sh
printf 'exit abc\necho never runs\n' | target/debug/tarnish; echo "status $?"
```

```text
tarnish: exit: abc: numeric argument required
status 2
```

## Rough edges

A few come from rustyline, the crate that does the line editing, and I left them alone:

- If you type a command and the line meant for it in one go, like `head -n 1` and then a line for `head`, the second line goes to tarnish instead of `head`. rustyline reads keys in chunks so it can keep what you type ahead, which means it grabs both lines before `head` starts. bash reads one key at a time, so `head` gets its line.
- A key you press in the split second when tarnish asks the terminal where the cursor is can get lost. It asks right before each prompt, to know whether the last program's output needs a fresh line first.
- The prompt and the editing always use the terminal tarnish was started from, so pointing stdin or stderr at a different terminal doesn't move the prompt there.
- Starting tarnish with more than 1,024 files already open crashes it on a Mac, because rustyline waits for keys with a system call that can't handle file numbers that high.

## Tests

```sh
cargo test
```

This runs a table of quoting cases against the parser, one for each rule above, and two property tests. One takes random words (any text, including `|`, `$` and non-ASCII), types each one as a few pieces quoted different ways and checks it parses back to the same words. The other cuts the closing quote off the last word and checks the error names the right quote. It also runs a smoke test that pipes a few scripts through the real binary and checks stdout, stderr and the exit status. CI runs it, plus clippy and rustfmt, on Linux and macOS for every push.

CI has no terminal, so the prompt, the keys and the signals don't get tested there. I checked those by driving tarnish through a pseudo-terminal with a script that types the keys and reads the screen back.

## How it's designed

Every line goes through the same three steps, in `run_line` in `src/main.rs`:

```rust
let line: Line = text.parse()?;
let Line::Command(words) = line else {
    return Ok(Flow::Continue(last));
};
let command = Command::resolve(words)?;
command.run(last)
```

`Line` (`src/line.rs`) only knows quoting. It turns the text into words and nothing else, so `cd` is just a word at that point. `Command::resolve` (`src/command.rs`) decides what the words mean, either one of the builtins or a program it found on `PATH`, and it only reads `PATH` and looks at the filesystem. `run` is the only step that changes anything, like starting a program or moving to another folder.

The line between splitting and meaning sits where bash puts it. bash decides what a command is after it expands variables (`X=exit; $X 7` exits with 7), so variables need a spot between the two steps, and with this split they get one without moving anything else.

Every error is one `AppError` with an `ErrorCode` (`src/error.rs`), and the code decides the exit status in one `match`. Each `?` in `run_line` ends up in `main`, which prints `tarnish: ` and the message in one place. `AppError` has no `From<io::Error>` on purpose, so an io error doesn't compile until it says what tarnish was doing and to which file.

`Input` (`src/input.rs`) is an enum, `Terminal` or `Pipe`, picked once at start. `Terminal` wraps rustyline for the prompt, editing and history. `Pipe` reads stdin one byte at a time so it never takes a line that belongs to the program it runs. `Input` also decides which errors end tarnish, since POSIX says a script stops at a line it can't parse and a terminal doesn't.

At a terminal, tarnish catches Ctrl-C, Ctrl-\ and `kill`'s default signal with a handler that does nothing, using signal-hook. Ignoring them would be simpler, but the program you start inherits an ignore, so `sleep` wouldn't stop either. A handler doesn't carry over, so the program gets the signal and tarnish carries on.

## What I'd add next

Right now `|`, `>`, `$` and the rest are plain text, so each of these is something new to build rather than something to undo.

- Pipes, `;`, `&&` and `||`: `Line` grows from one list of words into a list of commands joined by these, and `run` starts them and wires them up.
- Redirects (`<`, `>`, `>>`): parsed into `Line` next to the words, then applied when `run` starts the program.
- Background `&`: start the program and don't wait, which needs a list of jobs to check on.
- Variables and command substitution (`$(...)`): a new expansion step between `Line` and `resolve`, so `resolve` still gets the final words.
- `~` expansion and wildcards (`*`, `?`, `[...]`): the same expansion step, after variables.
- Comments: the grammar stops at a `#` that starts a word.
