# Spec Delta

## Purpose

Running lines that arrive through a pipe or file instead of a terminal: no prompt, every line in order, and the rest of the input left for the programs tarnish starts.

## ADDED Requirements

### Requirement: Piped lines run in order without a prompt
When stdin or stderr is not a terminal, tarnish SHALL show no prompt and do no line editing. It SHALL run each line in order, keep going after a line fails, and at the end of input exit with the last status. A line that doesn't parse, or an `exit` that fails, SHALL instead end tarnish with that line's status, as POSIX requires of a non-interactive shell.

#### Scenario: A script with a failure in the middle
- **WHEN** `printf 'cd /usr\ncd /nope\npwd\nfalse\n'` is piped into tarnish
- **THEN** stderr shows `tarnish: cd: /nope: No such file or directory`, stdout shows `/usr`, no prompt appears, and tarnish exits with status 1

#### Scenario: A line that doesn't parse ends the script
- **WHEN** `printf 'echo "abc\necho next\n'` is piped into tarnish
- **THEN** stderr shows `tarnish: unclosed double quote`, stdout shows nothing, and tarnish exits with status 2

### Requirement: tarnish reads no further than the line it runs
When reading from a pipe, tarnish SHALL read no further than the end of the line it is about to run, so a program it starts reads the lines that follow.

#### Scenario: A program reads the next line
- **WHEN** the lines `sh -c 'read x; echo got:$x'` and `payload` are piped into tarnish
- **THEN** it prints `got:payload`, and tarnish never runs `payload` as a command

### Requirement: A pipe left nonblocking is read like any other
When a read answers "try again" because the pipe was left in nonblocking mode, tarnish SHALL switch the pipe back to blocking and read again, reporting nothing. Before reading each line, tarnish SHALL switch the pipe back to blocking reads, as POSIX `sh` requires, so a program that left it nonblocking doesn't break the next one.

#### Scenario: The next line arrives late
- **GIVEN** tarnish's stdin is a pipe in nonblocking mode
- **WHEN** the line `echo next` arrives after tarnish has started reading
- **THEN** stdout shows `next`, stderr shows nothing, and tarnish exits with status 0

### Requirement: Signals take their default action
When stdin or stderr is not a terminal, tarnish SHALL catch no signals, so each takes its default action, as POSIX `sh` requires of a non-interactive shell.

#### Scenario: Ctrl-C during a piped script
- **GIVEN** the lines `sleep 5` and `echo after` are piped into tarnish, which runs in the terminal's foreground
- **WHEN** the user presses Ctrl-C while `sleep` runs
- **THEN** `sleep` and tarnish both end by SIGINT, and `after` is never printed

### Requirement: A line that isn't valid UTF-8 fails on its own
A piped line that isn't valid UTF-8 SHALL run nothing, SHALL report `tarnish: input is not valid UTF-8`, and SHALL set the last status to 1. The lines after it SHALL still run.

#### Scenario: A bad byte in one line
- **WHEN** a line holding the byte `0xFF`, then `echo next`, are piped into tarnish
- **THEN** stderr shows `tarnish: input is not valid UTF-8` and stdout shows `next`

### Requirement: A line with a NUL byte fails on its own
A piped line holding a NUL byte SHALL run nothing, SHALL report `tarnish: input has a NUL byte`, and SHALL set the last status to 1. The lines after it SHALL still run.

#### Scenario: A NUL byte in one line
- **WHEN** a line holding the byte `0x00`, then `echo next`, are piped into tarnish
- **THEN** stderr shows `tarnish: input has a NUL byte` and stdout shows `next`
