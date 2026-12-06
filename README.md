# tarnish

tarnish is a small shell written in Rust. The goal is a shell that runs any program on your `PATH`, has `cd`, `pwd` and `exit` built in, and follows the POSIX shell standard while it does it. Where the standard leaves it up to the shell, tarnish does what bash does, so your bash habits keep working.

It's still early. Right now it reads commands from a pipe, one line at a time, splits each line into words with bash's quoting rules, and runs it as a program or as one of the builtins. There's no prompt yet.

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

If it can't read its input at all, say you point it at a folder, it tells you and exits with 128. That's what POSIX asks for, even though bash, zsh and dash all just stop without a word.

```sh
target/debug/tarnish < /tmp; echo "status $?"
```

```text
tarnish: reading input: Is a directory
status 128
```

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

The one difference is that tarnish has no continuation lines, so every line stands on its own. If a line ends inside a quote, bash would keep reading the next lines looking for the closing quote. tarnish runs nothing and tells you which quote it was, with status 2 like bash, and since a pipe is a script, it stops there like POSIX says a script should. A backslash at the very end of a line just gets dropped, instead of joining the next line on.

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

`pwd` prints the path the OS hands back, with symlinks resolved. On a Mac `/tmp` is a link to `/private/tmp`, so after `cd /tmp` tarnish prints `/private/tmp` where bash prints `/tmp`. bash keeps its own copy of the path you typed to show you, and tarnish doesn't keep the current folder anywhere, it just asks the OS every time.

`exit` ends tarnish with the last status, or with the number you give it wrapped into 0 to 255 like bash does it, so `exit 300` gives 44 and `exit -1` gives 255. If the argument isn't a number, bash, zsh and dash all do something different, so tarnish goes with POSIX. It prints bash's error and sets the status to 2 (or 1 for `exit 1 2`), and in a script it stops right there instead of running the rest with a status nobody meant.

```sh
printf 'exit abc\necho never runs\n' | target/debug/tarnish; echo "status $?"
```

```text
tarnish: exit: abc: numeric argument required
status 2
```

## Tests

```sh
cargo test
```

This runs a table of quoting cases against the parser, one for each rule above, and a property test that takes random words (any text, including `|`, `$` and non-ASCII), quotes each one a random way and checks it parses back to the same words. It also runs a smoke test that pipes a few scripts through the real binary and checks stdout, stderr and the exit status. CI runs it, plus clippy and rustfmt, on Linux and macOS for every push.
