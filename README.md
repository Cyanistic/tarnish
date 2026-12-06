# tarnish

tarnish is a small shell written in Rust. The goal is a shell that runs any program on your `PATH`, has `cd`, `pwd` and `exit` built in, and acts like bash while it does it, so your bash habits keep working.

It's still early. Right now it reads commands from a pipe, one line at a time, and runs each one as a program. There's no prompt, no quoting and no builtins yet, so a line gets split into words on spaces and tabs and that's it.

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

## Tests

```sh
cargo test
```

This runs a smoke test that pipes a few scripts through the real binary and checks stdout, stderr and the exit status. CI runs it, plus clippy and rustfmt, on Linux and macOS for every push.
