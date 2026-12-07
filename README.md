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

When a command can't run, tarnish tells you why and which file it means, and sets the status POSIX asks for. That's 127 when the command doesn't exist, and 126 when it found it but can't run it, like a file without execute permission or a folder you typed the path of (a folder on your `PATH` just gets skipped). bash agrees on all of that except a path that goes through a file, like `/etc/hosts/x`, where it says 126 even though there's nothing there to run. zsh and dash say 127 like POSIX does, so tarnish goes with 127. A program killed by a signal gives 128 plus the signal number, so `kill -TERM` shows up as 143.

A script without a `#!` line at the top still runs. The OS doesn't know what to do with a file like that, so tarnish hands it to `/bin/sh`, same as every other shell. On a Mac the system already does that on its own, but on Linux the way Rust starts programs doesn't, so tarnish does it itself.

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

Something that looks like a failed read but isn't is a pipe left in nonblocking mode. Reading it while the next line is still on its way comes back with "try again" instead of waiting, so tarnish switches the pipe back to normal and keeps reading, same as bash and dash.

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

`exit` ends tarnish with the last status, or with the number you give it wrapped into 0 to 255 like bash does it, so `exit 300` gives 44 and `exit -1` gives 255. The number has to fit in 64 bits, and anything bigger counts as not a number. If the argument isn't a number, bash, zsh and dash all do something different, so tarnish goes with POSIX. It prints bash's error and sets the status to 2 (or 1 for `exit 1 2`), and in a script it stops right there instead of running the rest with a status nobody meant.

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

This runs a table of quoting cases against the parser, one for each rule above, and two property tests. One takes random words (any text, including `|`, `$` and non-ASCII), types each one as a few pieces quoted different ways and checks it parses back to the same words. The other cuts the closing quote off the last word and checks the error names the right quote. It also runs a smoke test that pipes a few scripts through the real binary and checks stdout, stderr and the exit status. CI runs it, plus clippy and rustfmt, on Linux and macOS for every push.
