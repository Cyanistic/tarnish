# Tasks

The groups follow `design/program.md`'s build order, one group per slice. Each slice ends with `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` passing, then CI on Linux and macOS once the repository exists. Probes are throwaway scripts that drive the real binary, compare it with bash, and are deleted afterwards.

## 1. Run a program from piped input

- [x] 1.1 Run `git init`, commit the papers, `AGENTS.md`, `docs/` and `.agents/` to the main branch, and commit `prototype/` to a throwaway branch `prototype/shape-2` with a note of what it settled; verify `git ls-tree main` has no `prototype/` and the branch has it
- [ ] 1.2 Add `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `clippy.toml`, `.gitignore` and `.github/workflows/ci.yml` with the settings in `program.md`; verify `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` pass
- [ ] 1.3 Create the branch `add-interactive-shell` from `main`; every slice is one commit on it, and the papers stay on `main` (A-2); verify `git branch --show-current` prints `add-interactive-shell`
- [ ] 1.4 Write `src/error.rs` (`ErrorCode::status`, `AppError` without `From<io::Error>`, `err!`, `reason`); verify that a `?` on an `io::Result` inside a function returning `AppError` fails to compile, then remove the attempt
- [ ] 1.5 Write `src/input.rs` with `Input::Pipe` (a duplicate of stdin read one byte at a time; a line that isn't valid UTF-8 fails on its own) and `src/main.rs` (the loop, `run_line`, `report`); verify `printf '\n  \n' | tarnish; echo $?` prints only `0`
- [ ] 1.6 Write `src/line.rs` with `Line`, `FromStr`, and the `words`, `word`, `bare` and `blanks` rules; verify `printf 'printf [%%s] a  b\n' | tarnish` prints `[a][b]`
- [ ] 1.7 Write `src/command.rs` (`Command::Program`, `resolve`, `run`, `Flow`) and `src/program.rs` (`find`, `at`, `on_path` with `access`, `./` for an empty `PATH` entry, `/usr/bin:/bin` when `PATH` is unset, `run` with argv[0] as typed and `PWD`); verify with a probe against bash: `nosuchcmd` (127), `./nope` (127), a file without execute permission (126), the only `PATH` match not executable (full path, 126), a mode-`0001` file skipped for a later match, a directory (126), `./closed/x` (126), an empty `PATH` entry, `PATH` unset, and a program ended by `TERM` (143)
- [ ] 1.8 Write `tests/smoke.rs` with the `Case` table and cases for running a program, `nosuchcmd`, a file without execute permission, a directory, and `head -n 1` followed by `payload` printing `payload`; verify `cargo test --locked` passes, and that the `head -n 1` case fails when `Input::Pipe` is temporarily switched to `io::stdin().lines()` (clippy refuses that too), then restore
- [ ] 1.9 Start `README.md` in Cyan's voice: what tarnish does so far and how to build and run it; verify every command in it runs as written
- [ ] 1.10 Commit slice 1, push the branch, and open one draft pull request into `main` for the whole change; verify CI passes on `ubuntu-24.04` and `macos-15`

## 2. Quoting

- [ ] 2.1 Add the `single_quoted`, `double_quoted`, `escaped` and `closing` rules and the trailing backslash to `src/line.rs`; verify `printf '[%s]' "two  spaces" 'single quoted' a"b c"d ''` prints `[two  spaces][single quoted][ab cd][]`, and `echo 'abc` prints `tarnish: unclosed single quote` with status 2
- [ ] 2.2 Add the table test (`Case`, `lines_split_into_words_as_bash_splits_them`) with at least one case for each of FR-004 to FR-011; verify `cargo test --locked` passes and every FR has a case (SC-003)
- [ ] 2.3 Add `proptest` as a dev-dependency and the round-trip property test (`Style`, `any_word`, `any_style`, `parsed_words`, `quoted_words_come_back_unchanged`); verify it passes, and that it fails when the `\$` escape inside double quotes is temporarily removed, then restore
- [ ] 2.4 Add smoke cases for the P1 `printf` line, the unclosed quote, `ls | wc` and `echo $HOME`; verify `cargo test --locked` passes
- [ ] 2.5 Probe against bash: each row of `product.md`'s quoting table, then thousands of random lines built from `a`, blanks, `'`, `"` and `\` run through `printf '<%s>'` in both; verify the same output or the same error status, delete the probe, and add a line to the README saying the lexer was checked against bash this way

## 3. cd, pwd and exit

- [ ] 3.1 Write `src/builtin.rs` (`Builtin`, `CdTarget` and `ExitWith` with `TryFrom<&[String]>`, and `Builtin::run`: `cd` with `HOME` from `env::var_os`, `pwd` with `writeln!`, `exit` as `Flow::Exit`); verify `printf 'cd /tmp\npwd\ncd\npwd\nexit 3\n' | tarnish; echo $?` prints the canonical `/tmp`, then `$HOME`, then `3`
- [ ] 3.2 Add `Command::Builtin` and the slice-pattern name match to `Command::resolve`, and end the loop on `Flow::Exit` in `src/main.rs`; verify that with an executable named `pwd` first on `PATH`, `pwd` still prints the current directory
- [ ] 3.3 Add smoke cases for the `cd`/`pwd`/`exit 3` script, `false` then `exit` (1), `exit abc` (message, status 2), `cd /nope` (message, directory unchanged) and `cd ~` (plain text); verify `cargo test --locked` passes
- [ ] 3.4 Probe against bash: every builtin message in `product.md`'s Interface, `cd ''` (message, 1), `cd -- /usr`, `pwd --`, an empty `HOME` (stays, 0), `printenv PWD` after `cd`, `exit 300` and `exit -1`, and `pwd` into a closed pipe (a write error, status 1, no panic); verify each matches bash once its prefix is swapped for `tarnish:`, except `cd ''`, which gives POSIX's message and 1, then delete the probe
- [ ] 3.5 Add the builtins to `README.md`; verify every command in it runs as written
- [ ] 3.6 Add POSIX's error rules (A-6): `ExitTooMany` and `Unreadable` in `src/error.rs`, `Input::ends_at` and a failed read as `Unreadable` in `src/input.rs`, `main` asking `ends_at` after each `report`, smoke cases for an unclosed quote, `exit abc` and `exit 1 2` ending piped input, and the README; verify `cargo test --locked` passes, that `tarnish < /tmp` prints `tarnish: reading input: Is a directory` and exits 128, and that the smoke cases fail when `ends_at` always answers no, then restore
- [ ] 3.7 Fix what the final review found (A-7): `set_blocking` for a pipe left nonblocking in `src/input.rs`; `/bin/sh` (A-8: with `--` before the path) on `ENOEXEC`, a path through a file as not found, and `start_and_wait` in `src/program.rs`; a smoke case for a script without `#!`, and the smoke test renamed `piped_p1_scenarios`; and the README; verify the smoke case fails on Linux CI before the fix and passes after, that a pipe left nonblocking by whoever started tarnish, or by a program it ran, is read on, and that `/etc/hosts/x` sets 127

## 4. The terminal, the README and the final pass

- [ ] 4.1 Add `Input::Terminal` (rustyline with `auto_add_history`), `prompt`, Ctrl-C at the prompt as `Next::Interrupted`, and Ctrl-D as `exit` on stderr then `Next::End`; verify with a pseudo-terminal probe (Python `pty` and `pyte`): the four prompt forms in Interface, ↑ recalling an earlier line, ← and → moving the cursor, Ctrl-C dropping a half-typed line with the status unchanged, Ctrl-D printing `exit` and ending with the last status, tarnish staying after `exit abc`, `exit 1 2` and an unclosed quote (A-6), and no prompt when stderr goes to a file (A-7). (A-8) Build rustyline with `buffer-redux`, bracketed paste off, and 500 lines of history with repeats kept, and switch stdin back to blocking before every line; verify that `echo one` and `echo two` typed during `sleep 1` both run, two pasted lines run in turn, ↑ three times then ↓ after `echo a`, `echo a`, `echo b` gives `echo a`, and a program that leaves stdin nonblocking doesn't break the next one
- [ ] 4.2 ~~Add `start` to `src/main.rs`: install the Ctrl-C guard before `Input::open`, and end with status 1 if either fails (D-3)~~ (A-8) Add `catch_signals` to `src/input.rs`, called by `Input::open` when it picks `Terminal`: signal-hook's `flag::register` for SIGINT, SIGQUIT and SIGTERM in place of ctrlc, with rustyline's `signal-hook` feature, and status 1 if it fails (D-3); verify with the pseudo-terminal probe that Ctrl-C during `sleep 30` stops `sleep`, tarnish stays, and the prompt shows `[130]`, (A-8) that Ctrl-\ does the same with `[131]`, that `kill -TERM` and `kill -QUIT` at the prompt leave tarnish running, and that Ctrl-C ends a piped script with SIGINT
- [ ] 4.3 Finish `README.md`: what tarnish does, how to build and run it, how it is designed, and what Cyan would add next, naming every feature in `product.md`'s first non-goal; Cyan rewrites the design and "what I'd add next" sections in his own words; verify it against FR-029
- [ ] 4.4 Final pass: a fresh probe across every P1 and P2 scenario, and SC-002's script comparing stdout, stderr and status with bash for every behavior where bash, zsh and dash agree; verify everything matches except SC-002's expected differences (`cd` and `pwd` through a symlink, `cd ''`, and input that can't be read), then delete the probe
- [ ] 4.5 Push slice 4, mark the pull request ready, and verify CI passes on Linux and macOS on its last commit (SC-004); Cyan reviews and merges it

## Workflow follow-up

- Archive the change once Cyan has reviewed the finished code, so the six capabilities become the main specs.
- Verify the archived specs read correctly under `openspec/specs/`.
