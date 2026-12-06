# tarnish

tarnish is a small shell written in Rust. The goal is a shell that runs any program on your `PATH`, has `cd`, `pwd` and `exit` built in, and acts like bash while it does it, so your bash habits keep working.

It's still early. Right now it reads commands from a pipe, one line at a time, and runs each one as a program, with bash's quoting rules for splitting the line into words. There's no prompt and no builtins yet.

## Building and running

You need Rust. The repo pins the toolchain in `rust-toolchain.toml`, so rustup grabs the right version on its own.

```sh
cargo build
printf 'echo hello from tarnish\nnosuchcmd\n' | target/debug/tarnish; echo "status $?"
```

```text
hello from tarnish
tarnish: nosuchcmd: command not found
status 127
```

When a command can't run, tarnish tells you why and which file it means, and sets the same status bash would. That's 127 when it can't find the command, and 126 when it found it but can't run it, like a file without execute permission or a directory. A program killed by a signal gives 128 plus the signal number, so `kill -TERM` shows up as 143.

tarnish also never reads past the end of the line it's about to run, so a program it starts can read the rest of the script, same as in bash.

```sh
printf 'head -n 1\nthis line goes to head\n' | target/debug/tarnish
```

```text
this line goes to head
```

If tarnish read ahead like most programs do, `head` would get nothing and tarnish would try to run `this` as a command.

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

The one difference is that tarnish has no continuation lines, so every line stands on its own. If a line ends inside a quote, bash would keep reading the next lines looking for the closing quote. tarnish runs nothing and tells you which quote it was, with status 2 like bash. A backslash at the very end of a line just gets dropped, instead of joining the next line on.

```sh
printf '%s\n' "echo 'abc" | target/debug/tarnish; echo "status $?"
```

```text
tarnish: unclosed single quote
status 2
```

Everything else is plain text for now. tarnish doesn't do pipes or variables yet, so `ls | wc` runs `ls` with `|` and `wc` as its two arguments, and `echo $HOME` prints `$HOME`. bash does the same with any character it doesn't give a meaning to, so when pipes or variables show up later, nothing has to be undone first.

The splitting is written with [winnow](https://crates.io/crates/winnow), one small parser per rule, so the code reads pretty much like the rules above. I checked it against bash by generating a few thousand random lines out of `a`, spaces, tabs, quotes and backslashes and running each one through bash and through tarnish. They printed the same thing every time, or both failed with the same status.

## Tests

```sh
cargo test
```

This runs a table of quoting cases against the parser, one for each rule above, and a property test that takes random words (any text, including `|`, `$` and non-ASCII), quotes each one a random way and checks it parses back to the same words. It also runs a smoke test that pipes a few scripts through the real binary and checks stdout, stderr and the exit status. CI runs it, plus clippy and rustfmt, on Linux and macOS for every push.
