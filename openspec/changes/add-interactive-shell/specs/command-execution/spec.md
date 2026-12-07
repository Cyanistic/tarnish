# Spec Delta

## Purpose

What a command name means and how tarnish runs it: builtins first, then a named file or a program found on `PATH`, started with the user's arguments and waited for, with POSIX's statuses when it can't run.

## ADDED Requirements

### Requirement: Builtins win over programs
`cd`, `pwd` and `exit` SHALL run as builtins, even when a program with the same name is on `PATH`.

#### Scenario: A pwd program on PATH
- **GIVEN** a folder on `PATH` holds an executable named `pwd` that prints `fake`
- **WHEN** the user enters `pwd`
- **THEN** tarnish prints the current directory, not `fake`

### Requirement: A command containing a slash names a file
A command containing `/` SHALL name a file to run directly, without searching `PATH`.

#### Scenario: A relative path
- **GIVEN** an executable `./hello` in the current directory that prints `hi`
- **WHEN** the user enters `./hello`
- **THEN** it prints `hi`, whatever `PATH` holds

### Requirement: Other commands are found on PATH
Any other command SHALL be looked up in the directories of `PATH`, in order. The first file with that name the user may run SHALL run; files with the name that the user may not run SHALL be skipped. An empty entry in `PATH` SHALL mean the current directory.

#### Scenario: A non-executable match is skipped
- **GIVEN** `PATH` is `/a:/b`, `/a/demo` is not executable, and `/b/demo` is
- **WHEN** the user enters `demo`
- **THEN** `/b/demo` runs

#### Scenario: An empty PATH entry
- **GIVEN** `PATH` is empty and an executable `./date` exists in the current directory
- **WHEN** the user enters `date`
- **THEN** `./date` runs

### Requirement: An unset PATH searches the standard folders
When `PATH` is unset, the search SHALL use `/usr/bin:/bin`.

#### Scenario: PATH unset
- **GIVEN** `PATH` is unset
- **WHEN** the user enters `date`
- **THEN** `/bin/date` or `/usr/bin/date` runs

### Requirement: A program runs with the user's words and waits
A program SHALL run with the parsed arguments, the command as typed for its own name (argv[0]), tarnish's environment and tarnish's terminal, and tarnish SHALL wait for it to end before reading the next line.

#### Scenario: Arguments as parsed
- **WHEN** the user enters `printf '[%s]' "two  spaces" 'single quoted'`
- **THEN** it prints `[two  spaces][single quoted]`

#### Scenario: The command as typed is the program's name
- **WHEN** the user enters `sh -c 'echo $0'`
- **THEN** it prints `sh`, not the full path of the file found on `PATH`

### Requirement: A script without #! runs with sh
A file the OS won't start because it doesn't know the format, such as an executable script without a `#!` line, SHALL run with `/bin/sh`, given its path and the arguments, as POSIX requires.

#### Scenario: A script without #!
- **GIVEN** an executable `./hello` that holds `echo hi` and no `#!` line
- **WHEN** the user enters `./hello`
- **THEN** it prints `hi` and the last status is 0

### Requirement: The last status comes from the program
After a program ends, the last status SHALL be its exit code, or 128 plus the number of the signal that ended it.

#### Scenario: An exit code
- **WHEN** the user enters `false`
- **THEN** the last status is 1

#### Scenario: Ended by a signal
- **WHEN** a program tarnish started is ended by `SIGTERM`
- **THEN** the last status is 143

### Requirement: A command that can't run reports why
When a command can't run, tarnish SHALL report why on stderr and set the status: 127 when the command isn't found on `PATH` or a named file doesn't exist, including a path that runs through a file; 126 when a named file is found but the user may not run it, or it is a directory. A directory on `PATH` SHALL be passed over. When the only match on `PATH` can't be run, the message SHALL name its full path.

#### Scenario: Not found on PATH
- **WHEN** the user enters `nosuchcmd`
- **THEN** stderr shows `tarnish: nosuchcmd: command not found` and the last status is 127

#### Scenario: A named file that doesn't exist
- **WHEN** the user enters `./nope`
- **THEN** stderr shows `tarnish: ./nope: No such file or directory` and the last status is 127

#### Scenario: A path through a file
- **WHEN** the user enters `/etc/hosts/x`
- **THEN** stderr shows `tarnish: /etc/hosts/x: Not a directory` and the last status is 127

#### Scenario: A named file without execute permission
- **GIVEN** `notes.txt` exists without execute permission
- **WHEN** the user enters `./notes.txt`
- **THEN** stderr shows `tarnish: ./notes.txt: Permission denied` and the last status is 126

#### Scenario: A directory
- **WHEN** the user enters `/tmp`
- **THEN** stderr shows `tarnish: /tmp: is a directory` and the last status is 126

#### Scenario: The only PATH match can't be run
- **GIVEN** `PATH` is `/a` and `/a/demo` exists without execute permission
- **WHEN** the user enters `demo`
- **THEN** stderr shows `tarnish: /a/demo: Permission denied` and the last status is 126
