# add-interactive-shell: product

Status: Locked on 2026-12-05 (Plannotator, "LGTM"), amended through A-8.

## Summary

```text
$ tarnish
~/Documents/projects/tarnish $ echo "two  spaces" 'single quoted' a"b c"d
two  spaces single quoted ab cd
~/Documents/projects/tarnish $ cd /tmp
/private/tmp $ pwd
/private/tmp
/private/tmp $ nosuchcmd --flag
tarnish: nosuchcmd: command not found
/private/tmp [127] $ ls | wc
ls: |: No such file or directory
ls: wc: No such file or directory
/private/tmp [1] $ cd
~ $ exit 3
$ echo $?
3
```

tarnish runs what the exercise asks for, any program on `PATH` plus `cd`, `pwd` and `exit`, ~~and behaves like bash while doing it~~ (A-6) and behaves as POSIX's shell standard says, like bash wherever the standard leaves a choice. Characters it gives no meaning to yet are plain text, so `ls | wc` hands `ls` two odd file names, and a pipe can be added later without anything to tear out first.

## Goal

The exercise: "Build an interactive command line shell. It should be able to execute any program on the current PATH and have builtin commands cd, pwd, and exit."

tarnish serves two readers. Someone typing into it brings bash habits and should find them working. An experienced Rust developer reading the code cold should find a small shell whose design shows where the next features go. The depth goes into how it is built, not how much it does.

## Prior art

Probed on 2026-12-05 on macOS (Darwin 25.6) with `/bin/bash` 3.2.57, `/bin/zsh` 5.9 and `/bin/dash`. Behavior came from piping scripts into each shell, and key handling from driving each through a pseudo-terminal. ~~bash is the reference. Where the three agree, tarnish matches them; where they disagree, the tarnish column is Cyan's pick from 2026-12-05, or an open unknown.~~ (A-6) POSIX (https://pubs.opengroup.org/onlinepubs/9799919799/, read on 2026-12-06) comes first. Where it leaves a case open, tarnish matches the three shells where they agree, with bash the reference; where they disagree too, the tarnish column is Cyan's pick, or an open unknown.

Running programs:

| Input | bash | zsh | dash | tarnish |
|---|---|---|---|---|
| `nosuchcmd` | `bash: nosuchcmd: command not found`, 127 | `zsh: command not found: nosuchcmd`, 127 | `dash: nosuchcmd: not found`, 127 | bash's wording, 127 |
| `./nope` (no such file) | `./nope: No such file or directory`, 127 | `no such file or directory: ./nope`, 127 | `./nope: not found`, 127 | bash's wording, 127 |
| (A-7) `/etc/hosts/x` (a path through a file) | `/etc/hosts/x: Not a directory`, 126 | `not a directory: /etc/hosts/x`, 127 | `/etc/hosts/x: not found`, 127 | bash's wording, 127: POSIX gives 127 to a named file that doesn't exist (2.9.1.6) |
| a file without execute permission | `Permission denied`, 126 | `permission denied`, 126 | `Permission denied`, 126 | bash's wording, 126 |
| a directory: `/tmp` | `/tmp: is a directory`, 126 | `permission denied: /tmp`, 126 | `/tmp: Permission denied`, 126 | bash's wording, 126 |
| (A-7) an executable script without a `#!` line | runs it | runs it | runs it | runs it with `/bin/sh`, as POSIX requires (2.9.1.6) |
| PATH holds a non-executable `foo` before an executable one | runs the executable one | same | same | same |
| PATH holds only a non-executable `only` | names the full path, 126 | names `only`, 126 | names `only`, 126 | U-1 |
| `pwd` when `/bin/pwd` is on PATH | the builtin runs | same | same | same |
| the program's own name (argv[0]) | as typed: `bash` | same | same | same |
| a program killed by SIGTERM | 143 (128 + 15) | 143 | 143 | 128 + the signal |

Builtins:

| Input | bash | zsh | dash | tarnish |
|---|---|---|---|---|
| `cd /tmp` then `pwd` (`/tmp` links to `/private/tmp` on macOS) | `/tmp` | `/tmp` | `/tmp` | `/private/tmp` |
| (A-7) `cd /tmp/..` then `pwd` | `/` | `/` | `/` | `/private`, the folder above where the link points |
| `cd /nope` | `cd: /nope: No such file or directory`, 1 | `cd: no such file or directory: /nope`, 1 | `cd: can't cd to /nope`, 2 | bash's wording, 1 |
| (A-6) `cd ''` | stays, 0 | stays, 0 | stays, 0 | `cd: : No such file or directory`, 1: POSIX makes an empty name an error |
| (A-6) `cd -- /usr`, `pwd --` | `--` dropped | same | same | same, as POSIX's utility syntax guidelines require |
| `cd /tmp /usr` | ignores `/usr` | swaps `/tmp` for `/usr` in the path | ignores `/usr` | `cd: too many arguments` |
| `pwd extra` | ignores `extra` | `pwd: too many arguments`, 1 | ignores `extra` | `pwd: too many arguments`, 1 |
| `cd` with `HOME` unset | `cd: HOME not set`, 1 | does nothing | does nothing | bash's wording, 1 |
| (A-6) `cd` with `HOME` empty | stays, 0 | stays, 0 | stays, 0 | same: POSIX leaves it to the shell |
| `exit` after `false` | exits 1 | exits 1 | exits 1 | exits 1 |
| `exit 300`, `exit -1` | 44, 255 | 44, 255 | 44, error | 44, 255 |
| `exit abc` | error, exits 255 | exits 0, no message | error, exits 2 | ~~error, stays, 2~~ (A-6) error, 2; stays at a terminal, ends piped input (POSIX 2.8.1) |
| `exit 1 2` | error, stays | error, stays | exits 1 | ~~error, stays, 2~~ (A-6) error, 1; stays at a terminal, ends piped input (POSIX 2.8.1) |
| `date` with `PATH` unset | runs, from its own list | runs, from its own list | runs, from its own list | runs, from `/usr/bin:/bin` (A-2) |
| `date` with `PATH` empty and `./date` present | runs `./date` | not found | runs `./date` | runs `./date` (A-2) |

Input and keys:

| Input or key | bash | zsh | dash | tarnish |
|---|---|---|---|---|
| an empty or blank line | status unchanged | same | same | same |
| input from a pipe | no prompt; errors carry `line N:` | no prompt, no line number | no prompt; errors carry `N:` | no prompt, no line number |
| error prefix | argv[0] as given | always `zsh` | argv[0] as given | always `tarnish` |
| an unclosed quote at end of input | error, 2 | error, 1 | error, 2 | U-5 |
| (A-6) an unclosed quote, then `echo next`, piped | stops, 2 | stops, 1 | stops, 2 | stops, 2 (POSIX 2.8.1) |
| (A-6) piped input that can't be read (stdin is a folder) | stops quietly | same | same | `tarnish: reading input: Is a directory`, 128 (POSIX 2.8.1 and `sh`, EXIT STATUS) |
| (A-7) a pipe left in nonblocking mode, its next line arriving late | reads on | reads on | prints `turning off NDELAY mode`, reads on | reads on, quietly |
| (A-7) stdin a terminal, stderr sent to a file | not interactive: no prompt | interactive | interactive, its prompt goes to the file | not interactive, as POSIX `sh` defines it |
| `echo abc\` at end of input | prints `abc` | same | same | U-4 |
| a piped script whose line `sh -c 'read x; echo got:$x'` is followed by `payload` | prints `got:payload` | same | prints `got:`, then `payload: not found` | bash's (A-1) |
| Ctrl-C during `sleep 5` | sleep stops, the shell stays, 130 | not probed | not probed | bash's behavior |
| Ctrl-C at the prompt | drops the line, status unchanged | drops the line, 130 | drops the line, 130 | U-2 |
| Ctrl-D on an empty line | prints `exit`, exits with the last status | prints a newline, same status | prints a newline, same status | U-3 |
| (A-8) Ctrl-\ during `sleep 30` | `sleep` stops, `Quit: 3`, the shell stays, 131 | same, with `zsh: quit` | same as bash | `sleep` stops, tarnish stays, 131, no message (U-6) |
| (A-8) `kill -TERM` or `kill -QUIT` sent to the shell at its prompt | stays | stays | stays | stays, as POSIX `sh` requires (ASYNCHRONOUS EVENTS) |
| (A-8) Ctrl-C during `sleep 5`, in a script piped into the shell | the shell ends too, by SIGINT | same | same | same: POSIX `sh` takes the standard action when not interactive |
| (A-8) `echo one` and `echo two` typed while `sleep 1` runs | both run | both run | both run | both run |
| (A-8) two lines pasted at the prompt | each runs as it arrives | both wait on the line for Enter, then run | each runs as it arrives | each runs as it arrives |
| (A-8) `head -n 1` and a line for it, typed in one burst | `head` gets the line | not probed | not probed | the line runs as a command (Non-goals) |
| (A-8) a program leaves its terminal stdin nonblocking | the next program reads it blocking | same | same, after `sh: turning off NDELAY mode` | same, quietly: POSIX `sh` turns blocking reads back on (STDIN) |
| (A-8) history kept at a terminal | 500 lines, repeats kept | 30 lines, repeats kept | none | 500 lines, repeats kept: POSIX asks for at least 128 |

Quoting, where all three agree (each bracket is one argument):

| Input | Arguments |
|---|---|
| `a"b c"d` | `[ab cd]` |
| `''` | `[]` |
| `'x y'` | `[x y]` |
| `e\ f` | `[e f]` |
| `x\ay` | `[xay]` |
| `"q\"z"` `"back\\slash"` `"dollar\$"` ``"tick\`"`` | `[q"z]` `[back\slash]` `[dollar$]` ``[tick`]`` |
| `"a\b"` | `[a\b]` |
| `'single\n'` | `[single\n]` |

## User stories

### P1: Run any program on PATH

Given `/bin` and `/usr/bin` on `PATH`,
when the user types `ls -la /tmp`,
then `ls` runs with the arguments `-la` and `/tmp`, its output appears, and the prompt comes back.

Given a program that prints its arguments,
when the user types `printf '[%s]' "two  spaces" 'single quoted' a"b c"d ''`,
then it prints `[two  spaces][single quoted][ab cd][]`.

(A-1) Given a piped script whose line `sh -c 'read x; echo got:$x'` is followed by the line `payload`,
when tarnish runs the first line,
then `sh` reads `payload` and prints `got:payload`, and tarnish never runs `payload` as a command.

Tested on its own by piping the lines into `tarnish` and comparing stdout and exit status with bash's for the same script.

### P1: cd, pwd and exit

Given tarnish started anywhere,
when the input is `cd /tmp`, `pwd`, `cd`, `pwd`, `exit 3`,
then it prints `/private/tmp` (`/tmp` on Linux), then the value of `$HOME`, and exits with status 3.

Given the last command was `false`,
when the user types `exit` or presses Ctrl-D on an empty line,
then tarnish exits with status 1.

Given a typo,
when the user types `exit abc`,
then tarnish prints `tarnish: exit: abc: numeric argument required` and keeps running. (A-6) From a pipe, it stops there with status 2, as POSIX requires of a script.

Tested on its own with `printf 'cd /tmp\npwd\ncd\npwd\nexit 3\n' | tarnish; echo "status $?"`.

### P1: Failures say what failed

Given no program named `nosuchcmd`,
when the user types `nosuchcmd`,
then stderr shows `tarnish: nosuchcmd: command not found` and the next prompt shows `[127]`.

Given `notes.txt` without execute permission,
when the user types `./notes.txt`,
then stderr shows `tarnish: ./notes.txt: Permission denied` and the next prompt shows `[126]`.

Given no `/nope`,
when the user types `cd /nope`,
then stderr shows `tarnish: cd: /nope: No such file or directory`, the prompt shows `[1]`, and the current directory is unchanged.

Given the user types `echo 'abc` and presses Enter,
then nothing runs and stderr shows `tarnish: unclosed single quote` (U-5). (A-6) From a pipe, tarnish stops there with status 2.

Tested on its own by piping each line through `tarnish` with stderr captured, and comparing with bash's output once bash's prefix is swapped for `tarnish:`.

### P2: Unsupported syntax is plain text

Given the user types `ls | wc`,
then `ls` runs with the arguments `|` and `wc` and reports both as missing files.

Given the user types `echo $HOME`,
then it prints `$HOME`.

Given the user types `cd ~`,
then stderr shows `tarnish: cd: ~: No such file or directory`.

Tested on its own with a piped script.

### P2: Interactive use survives Ctrl-C and remembers lines

Given `sleep 30` is running,
when the user presses Ctrl-C,
then `sleep` stops and tarnish shows its prompt with `[130]`.

Given a half-typed line,
when the user presses Ctrl-C,
then the line is dropped and a fresh prompt appears.

Given the user ran `ls -la` earlier in the session,
when they press ↑,
then `ls -la` is back on the line to edit, and ← and → move the cursor.

(A-8) Given `sleep 30` is running,
when the user presses Ctrl-\,
then `sleep` stops and tarnish shows its prompt with `[131]`.

(A-8) Given tarnish is at its prompt,
when it gets SIGTERM or SIGQUIT from `kill`,
then it keeps running.

(A-8) Given `sleep 1` is running,
when the user types `echo one` and `echo two`, each followed by Enter,
then both run once `sleep` ends.

(A-8) Given the user pastes `echo one` and `echo two` as two lines,
then each runs in turn.

Tested on its own by driving `tarnish` through a pseudo-terminal (Python's `pty` module), because piped input has no prompt or line editing.

### P3: A reviewer can read, build and judge it

Given the public repository,
when a reviewer opens it,
then the README says what tarnish does, how to build and run it, how it is designed and what Cyan would add next, and CI shows build, tests and clippy passing on Linux and macOS.

Tested on its own by a CI run on the shared commit and a read of the README against this list.

## Interface

tarnish takes no arguments. It is started as `tarnish`, or `cargo run` during development.

The prompt:

```text
~/Documents/projects/tarnish $        inside home: starts with ~
~ $                                   home itself
/private/tmp $                        outside home: the full path
/private/tmp [127] $                  the last status was not 0
```

Keys, when ~~input is a terminal~~ (A-7) stdin and stderr are both terminals:

| Key | At the prompt | While a program runs |
|---|---|---|
| Ctrl-C | drops the line, shows a fresh prompt | reaches the program; tarnish stays |
| (A-8) Ctrl-\ | drops the line, like Ctrl-C | reaches the program; tarnish stays |
| Ctrl-D | on an empty line: prints `exit`, exits with the last status | reaches the program as end of its input |
| ← → | move within the line | |
| ↑ ↓ | step through this session's earlier lines | |

(A-8) Keys typed while a program runs wait for the next prompt, and pasted lines run one at a time, as if typed.

Messages, on stderr, with the status each sets:

```text
tarnish: nosuchcmd: command not found               127
tarnish: ./nope: No such file or directory          127
tarnish: /etc/hosts/x: Not a directory              127 (A-7)
tarnish: ./notes.txt: Permission denied             126
tarnish: /tmp: is a directory                       126
tarnish: cd: /nope: No such file or directory       1
tarnish: cd: /etc/hosts: Not a directory            1
tarnish: cd: HOME not set                           1
tarnish: cd: too many arguments                     1
tarnish: pwd: too many arguments                    1
tarnish: exit: abc: numeric argument required       2   piped input ends here (A-6)
tarnish: exit: too many arguments                   1   piped input ends here (A-6)
tarnish: unclosed single quote                      2   piped input ends here (U-5, A-6)
tarnish: unclosed double quote                      2   piped input ends here (U-5, A-6)
tarnish: reading input: Is a directory              128 tarnish ends (A-6)
```

Input from a pipe:

```text
$ printf 'cd /usr\ncd /nope\npwd\nfalse\n' | tarnish; echo "status $?"
tarnish: cd: /nope: No such file or directory
/usr
status 1
```

## Non-goals

- Pipes, redirects, `&&`, `||`, `;`, background `&`, variables, wildcards, `~` expansion, comments and command substitution. Their characters stay plain text until each is built (FR-009), and the README's "what I'd add next" covers them.
- `cd -` and `OLDPWD`.
- The logical `pwd`. After `cd /tmp` on macOS, tarnish prints `/private/tmp` where bash prints `/tmp`. (A-7) The same goes for `cd`: `cd /tmp/..` goes to `/private`, the folder above where the link points, where bash goes to `/`.
- (A-7) `CDPATH`, and the `-L` and `-P` options of `cd` and `pwd`. POSIX requires them. tarnish ignores `CDPATH` and treats `-L` and `-P` like any other argument.
- Continuation lines. A line is always complete, so an unclosed quote is an error rather than a `> ` prompt for more.
- Tab completion and a saved history file.
- (A-8) Handing a typed-ahead line to the program it was meant for. Typed in one burst, `head -n 1` and a line for `head` give `head` that line in bash, which reads keys one at a time; tarnish's line editor reads them in blocks, so the line waits for tarnish and runs as a command once `head` ends.
- Job control: `&`, Ctrl-Z, `fg`, `bg`.
- A startup file like `.bashrc`.
- Running a script file (`tarnish script.sh`) or `tarnish -c '...'`.
- Builtins beyond `cd`, `pwd` and `exit`. `echo` and the rest run as programs from `PATH`.
- Windows.

## Functional requirements

Reading input:

- **FR-001** When ~~stdin is a terminal~~ (A-7) stdin and stderr are both terminals, which is how POSIX `sh` defines an interactive shell, tarnish MUST show the prompt (FR-024) and read each line with line editing: ← and → move within the line, and ↑ and ↓ step through lines entered earlier in the same session. Nothing is saved between sessions. (A-8) The last 500 lines are kept, repeats included, as bash keeps them.
- **FR-002** When ~~stdin is not a terminal~~ (A-7) stdin or stderr isn't a terminal, tarnish MUST show no prompt and do no line editing. It MUST run each line in order, keep going after a line fails, and at end of input exit with the last status. (A-6) A line that doesn't parse (FR-010) or an `exit` that fails (FR-022) MUST instead end tarnish with that line's status, as POSIX requires of a non-interactive shell (2.8.1). (A-1) It MUST read no further than the end of the line it is about to run, so a program it starts reads the lines that follow, as POSIX `sh` requires (STDIN section) and bash and zsh do.
- **FR-003** An empty or blank line MUST run nothing and leave the last status unchanged.
- **FR-031** (A-6) When input can't be read, tarnish MUST report `tarnish: reading input: ` with the OS's reason and exit with status 128, at a terminal or from a pipe, as POSIX requires (2.8.1, and `sh`, EXIT STATUS). (A-7) A read that answers "try again" because the pipe was left in nonblocking mode hasn't failed: tarnish MUST switch the pipe back to blocking and read again, as bash and dash do. (A-8) Before reading each line, at a terminal too, tarnish MUST switch stdin back to blocking reads, as POSIX `sh` requires (STDIN), so a program that left it nonblocking doesn't break the next program that reads it.

Words and quoting:

- **FR-004** Unquoted spaces and tabs MUST separate words. The first word is the command and the rest are its arguments.
- **FR-005** Between single quotes, every character MUST be literal.
- **FR-006** Between double quotes, every character MUST be literal, except that a backslash before `"`, `\`, `$` or `` ` `` is removed and the character after it kept. Before any other character, the backslash stays.
- **FR-007** Outside quotes, a backslash MUST be removed and the character after it taken literally, including a space or a quote.
- **FR-008** Quoted and unquoted pieces with no space between them MUST form one word, and a word made only of quotes (`''`, `""`) MUST be an empty argument.
- **FR-009** Every other character MUST be ordinary text, including the ones other shells give meaning to: `|`, `&`, `;`, `<`, `>`, `(`, `)`, `$`, `` ` ``, `*`, `?`, `[`, `~` and `#`.
- **FR-010** A line that ends inside a quote MUST run nothing and report an error (U-5).
- **FR-011** ~~A backslash at the very end of a line MUST be dropped (U-4).~~ (A-7) A lone backslash at the very end of a line, one no other backslash escapes, MUST be dropped (U-4). `abc\\` at the end still gives `abc\`.

Running commands:

- **FR-012** `cd`, `pwd` and `exit` MUST run as builtins, even when a program with the same name is on `PATH`.
- **FR-013** A command containing `/` MUST name a file to run directly, without searching `PATH`.
- **FR-014** Any other command MUST be looked up in the directories of `PATH`, in order. The first executable file with that name runs; non-executable files with the name are skipped. (A-2) When `PATH` is unset, the search MUST use `/usr/bin:/bin`; an empty entry in `PATH` means the current directory.
- **FR-015** A program MUST run with the parsed arguments, the command as typed for its own name (argv[0]), tarnish's environment and tarnish's terminal, and tarnish MUST wait for it to end.
- **FR-016** After a program ends, the last status MUST be its exit code, or 128 plus the signal number when a signal ended it (130 for Ctrl-C).
- **FR-017** When a command can't run, tarnish MUST report why and set the status: 127 when the command isn't found on `PATH` or a named file doesn't exist; 126 when the file is found but isn't executable or is a directory. Wording as in Interface. (A-7) A named path that runs through a file, like `/etc/hosts/x`, doesn't exist either, so it gets 127 with the OS's reason, `Not a directory`. A directory is 126 when the user names it; on `PATH` it is passed over, as bash does.

- **FR-032** (A-7) A file the OS won't start because it doesn't know the format, such as an executable script without a `#!` line, MUST run with `/bin/sh`, given its path and the arguments, as POSIX requires (2.9.1.6) and bash, zsh and dash do.

Builtins:

- **FR-018** `cd DIR` MUST change the current directory to DIR, and `cd` alone to `$HOME`. On success the status is 0, and the `PWD` environment variable holds the new directory as the OS reports it, so programs tarnish starts see it. (A-6) A first argument `--` MUST be dropped, so `cd -- DIR` is `cd DIR` (POSIX's utility syntax guidelines). When `HOME` is set but empty, a bare `cd` MUST do nothing and set 0, as bash, zsh and dash do, since POSIX leaves it open.
- **FR-019** `cd` MUST fail with status 1, leaving the directory unchanged, when `HOME` is unset (bare `cd`), when DIR is empty, as in `cd ''` (A-6, required by POSIX `cd`), or can't be entered (the message carries the OS's reason), or when given more than one argument.
- **FR-020** `pwd` MUST print the current directory as the OS reports it; after `cd /tmp` on macOS that is `/private/tmp`. ~~Given any argument, it MUST fail with status 1.~~ (A-6) Given any argument other than a first `--`, it MUST fail with status 1.
- **FR-021** `exit` MUST end tarnish with the last status, and `exit N` with N wrapped into 0 to 255 (`300` gives 44, `-1` gives 255). (A-7) N MUST fit in a signed 64-bit number; a larger one isn't a whole number (FR-022).
- **FR-022** ~~`exit` with an argument that isn't a whole number, or with more than one argument, MUST report an error and set status 2, and tarnish MUST keep running.~~ (A-6) `exit` with an argument that isn't a whole number MUST report an error and set status 2, and with more than one argument MUST report an error and set status 1. At a terminal tarnish MUST then keep running; from a pipe it MUST end with that status (FR-002).
- **FR-023** Ctrl-D on an empty line MUST act like `exit` with no argument, after printing `exit` (U-3).

The prompt and keys:

- **FR-024** The prompt MUST be the current directory, with `$HOME` and anything below it written from `~`, followed by `$ `. When the last status isn't 0, ` [N]` MUST sit between them: `~/src [1] $ `. (A-8) A `HOME` of `/`, or an empty one, isn't written as `~`, as in bash.
- **FR-025** Ctrl-C at the prompt MUST drop the line being typed and show a fresh prompt, leaving the last status unchanged (U-2).
- **FR-026** Ctrl-C while a program runs MUST reach the program. tarnish MUST keep running and show the prompt once the program ends. (A-8) The same holds for Ctrl-\.
- **FR-033** (A-8) At a terminal (FR-001), tarnish MUST survive SIGINT, SIGQUIT and SIGTERM, as POSIX `sh` requires of an interactive shell (ASYNCHRONOUS EVENTS), while the program it runs gets each signal's default action. From a pipe (FR-002) it MUST take each signal's default action, so Ctrl-C ends it along with the program, as it ends bash, zsh and dash.
- **FR-034** (A-8) At a terminal, keys typed while a program runs MUST wait for the next prompt, and lines pasted together MUST run one after another, as if typed.

Errors:

- **FR-027** Every error tarnish reports MUST go to stderr as `tarnish: `, then the builtin's name when a builtin failed, then the path or command involved, then the reason. Input from a pipe MUST NOT add line numbers.

The deliverable:

- **FR-028** The public repository MUST hold the code, its openspec papers, `AGENTS.md` and `.agents/`.
- **FR-029** A README in Cyan's voice MUST cover what tarnish does, how to build and run it, how it is designed, and what he'd add next, naming each feature in the first bullet of Non-goals.
- **FR-030** CI MUST build tarnish and run its tests and clippy on Linux and macOS for every push.

## Success criteria

- **SC-001** Every P1 and P2 scenario passes on macOS. Every piped P1 scenario also passes on Linux (U-7).
- **SC-002** For a piped script that exercises each behavior where bash, zsh and dash agree, tarnish's stdout and exit status equal bash's, and its stderr equals bash's once `bash: line N:` is replaced with `tarnish:`. ~~`pwd` through a symlink is the one expected difference.~~ (A-6) The expected differences are ~~`pwd`~~ (A-7) `cd` and `pwd` through a symlink, and the cases where POSIX overrules all three shells: `cd ''` and input that can't be read.
- **SC-003** The lexer and parser tests hold at least one case for each of FR-004 to FR-011.
- **SC-004** CI passes on the commit whose link is shared, with no clippy warnings.

## Open unknowns

U-1 to U-7 were settled as recommended when the paper was locked.

- **U-1** When the only match on `PATH` isn't executable, the message can name the full path, as bash does (`tarnish: /usr/local/bin/foo: Permission denied`), or the typed name, as zsh and dash do (`tarnish: foo: Permission denied`). Recommendation: the full path, because it says which file to fix.
- **U-2** Ctrl-C at the prompt can leave the last status alone, as bash 3.2 does, or set it to 130, as zsh and dash do. Recommendation: leave it alone. No command ran, and the prompt shouldn't show `[130]` every time someone clears a line.
- **U-3** Ctrl-D on an empty line can print `exit` first, as bash does, or just a newline, as zsh and dash do. Recommendation: `exit`, because bash is the reference and it says why the shell went away.
- **U-4** All three shells read a line-ending backslash as "continued on the next line", so at end of input `echo abc\` prints `abc`. tarnish has no continuation lines. Recommendation: drop the backslash, which gives the same output all three shells give.
- **U-5** An unclosed quote needs a message and a status. Recommendation: `tarnish: unclosed single quote` or `tarnish: unclosed double quote`, status 2, as bash and dash use 2 (zsh uses 1).
- **U-6** Three smaller calls made without asking: tarnish ignores any arguments passed to it; when a signal ends a program, tarnish reports only the status (bash also prints a line such as `Terminated: 15`); `cd` and `pwd` errors use status 1. Recommendation: all three as written.
- **U-7** Permanent tests are planned for the lexer and parser only, so CI on Linux would check only those, and every piped scenario would stay unverified on Linux. Recommendation: one permanent smoke script in CI that pipes the P1 scenarios through `tarnish` and checks stdout, stderr and status. Its blind spot is everything that needs a terminal: the prompt, line editing and keys.

## Notes for the architecture stage

These came up in chat and belong to the next paper, not this one:

- The plan is layered: lex, parse into a syntax tree, execute. The tree has room for pipelines and redirects without building them (Cyan, 2026-12-04).
- Hand-written tokenizer or `nom`: open, leaning hand-written.
- Which line-editing crate serves FR-001 and FR-025.
- `mitsein`'s `Vec1` for lists that can't be empty, as Ship uses it.
- Ctrl-C reaches every process in the terminal's foreground group, tarnish included, so tarnish has to survive it while the program takes it (FR-025, FR-026).

## Amendments

### A-8 (2026-12-07): slice 4's review fixes

A review of slice 4 found tarnish falling short of POSIX and bash at a terminal, all probed on 2026-12-07 against bash, zsh and dash. `kill -TERM` or `kill -QUIT` at the prompt, and Ctrl-\ while a program ran, ended tarnish, where POSIX `sh` says an interactive shell survives them; from a pipe, Ctrl-C left tarnish running the rest of the script, where POSIX takes the standard action and all three shells end (FR-033). Lines typed while a program ran were lost after the first, and two pasted lines ran as one broken command (FR-034). A program that left its terminal stdin nonblocking broke the next one (FR-031). History kept 100 lines and dropped repeats, where bash keeps 500 with repeats and POSIX asks for at least 128 (FR-001). A typed-ahead line meant for a program joins the non-goals, and FR-024 now says what the prompt already did with a `HOME` of `/`. Approved in chat: "sounds good! make those fixes!". Touches Prior art, the P2 terminal story, Interface, Non-goals, FR-001, FR-024, FR-026 and FR-031; adds FR-033 and FR-034.

### A-7 (2026-12-07): the final review's fixes

A review of slices 1 to 3 against POSIX found three bugs and some gaps in this paper, all probed on 2026-12-07. A script without a `#!` line runs on macOS but not on Linux, where Rust starts programs through a C library call that doesn't fall back to `sh`; POSIX 2.9.1.6 requires that fallback, and bash, zsh and dash all have it (FR-032). `/etc/hosts/x` gave 126, where POSIX gives 127 to a named file that doesn't exist, as zsh and dash do; bash gives 126 (FR-017). A pipe left in nonblocking mode made tarnish quit with `reading input: Try again` and 128, where bash, zsh and dash read on (FR-031). POSIX `sh` counts a shell as interactive only when stdin and stderr are both terminals, as bash does; zsh and dash only look at stdin (FR-001, FR-002). `CDPATH` and `-L`/`-P` join the non-goals beside `cd -`, the logical `cd` joins the logical `pwd`, and FR-011 and FR-021 now say what the code already did. Approved in chat: "sunds good. go for it". Touches Prior art, Interface, Non-goals, FR-001, FR-002, FR-011, FR-017, FR-021, FR-031 and SC-002; adds FR-032.

### A-6 (2026-12-06): POSIX first

`AGENTS.md` now puts POSIX's shell standard ahead of the three shells: where it decides a case, tarnish follows it, and where it leaves the case open, the shells' agreement and then Cyan's pick decide as before. Read against POSIX 2.8.1 and the `sh`, `cd` and `pwd` pages, that changes five things. From a pipe, which POSIX counts as a non-interactive shell, a line that doesn't parse or a failed `exit` now ends tarnish with that line's status, as bash, zsh and dash already do at an unclosed quote. Input that can't be read reports `tarnish: reading input: {reason}` and exits 128, where all three shells stop quietly. `cd ''` fails, as POSIX requires, where all three stay put. `cd` and `pwd` drop a first `--`, as all three do. `exit 1 2` sets 1, as bash and zsh do, where this paper had 2. An empty `HOME` stays put with status 0, as all three do, since POSIX leaves it open. Interface's `exit` lines said tarnish keeps running, and `exit 1 2` set 2. Approved in chat: "yep i agree with all of those", and "Stay put, 0" for an empty `HOME`. Touches the Summary, Prior art, the `exit abc` and unclosed-quote stories, Interface, FR-002, FR-018 to FR-020, FR-022 and SC-002; adds FR-031.

### A-2 (2026-12-05): a search path when `PATH` is unset

bash, zsh and dash all still run `date` with `PATH` unset, each from its own built-in list; `/usr/bin` and `/bin` are the only folders all three lists share. An empty `PATH` entry means the current folder in bash and dash (zsh finds nothing), and tarnish follows bash. Came up while drafting the program paper (D-2). Approved in chat: "i agree with your suggestions". Touches Prior art and FR-014.

### A-1 (2026-12-05): a program can read the rest of a piped script

The audit of the architecture prototype found that tarnish read ahead on piped input, so `sh -c 'read x; ...'` got nothing and the next line ran as a command, as in dash. bash and zsh hand the program the following lines, and POSIX `sh` requires it: the shell "shall not read ahead in such a manner that any characters intended to be read by the invoked command are consumed by the shell" (https://pubs.opengroup.org/onlinepubs/9799919799/utilities/sh.html, STDIN). Approved in chat: "perfect, then we do bash/zsh method". Touches Prior art, the first P1 story and FR-002.
