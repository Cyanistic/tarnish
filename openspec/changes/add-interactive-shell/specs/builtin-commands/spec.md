# Spec Delta

## Purpose

What the builtins `cd`, `pwd` and `exit` do with their arguments, how each one fails, and what status each leaves behind.

## ADDED Requirements

### Requirement: cd changes the current directory
`cd DIR` SHALL change tarnish's current directory to DIR and set the status to 0. Programs tarnish starts afterwards SHALL see the new directory, as the OS reports it, in the `PWD` environment variable. A first argument `--` SHALL be dropped, as POSIX's utility syntax guidelines require.

#### Scenario: Changing directory
- **WHEN** the user enters `cd /usr`, then `pwd`
- **THEN** it prints `/usr` and the last status is 0

#### Scenario: Programs see PWD
- **WHEN** the user enters `cd /usr`, then `printenv PWD`
- **THEN** it prints `/usr`

#### Scenario: A first --
- **WHEN** the user enters `cd -- /usr`, then `pwd`
- **THEN** it prints `/usr`

### Requirement: cd alone goes home
`cd` with no argument SHALL change to the directory in `HOME`. When `HOME` is set but empty, it SHALL do nothing and set the status to 0, as bash, zsh and dash do; POSIX leaves this case to the shell.

#### Scenario: Bare cd
- **GIVEN** `HOME` is `/Users/someone`
- **WHEN** the user enters `cd`, then `pwd`
- **THEN** it prints `/Users/someone`

#### Scenario: HOME empty
- **GIVEN** `HOME` is set to the empty string and the current directory is `/usr`
- **WHEN** the user enters `cd`, then `pwd`
- **THEN** it prints `/usr`, and nothing is reported

### Requirement: cd failures leave the directory unchanged
`cd` SHALL fail with status 1 and leave the current directory unchanged when `HOME` is unset (bare `cd`), when DIR is empty (POSIX requires this) or can't be entered (the message carries the OS's reason), or when given more than one argument.

#### Scenario: A missing directory
- **WHEN** the user enters `cd /nope`
- **THEN** stderr shows `tarnish: cd: /nope: No such file or directory`, the last status is 1, and the directory is unchanged

#### Scenario: Not a directory
- **WHEN** the user enters `cd /etc/hosts`
- **THEN** stderr shows `tarnish: cd: /etc/hosts: Not a directory` and the last status is 1

#### Scenario: An empty name
- **WHEN** the user enters `cd ''`
- **THEN** stderr shows `tarnish: cd: : No such file or directory`, the last status is 1, and the directory is unchanged

#### Scenario: HOME unset
- **GIVEN** `HOME` is unset
- **WHEN** the user enters `cd`
- **THEN** stderr shows `tarnish: cd: HOME not set` and the last status is 1

#### Scenario: Too many arguments
- **WHEN** the user enters `cd /a /b`
- **THEN** stderr shows `tarnish: cd: too many arguments` and the last status is 1

### Requirement: pwd prints the current directory
`pwd` SHALL print the current directory as the OS reports it, with symlinks resolved. Given any argument other than a first `--`, it SHALL fail with status 1.

#### Scenario: The OS's path
- **WHEN** the user enters `cd /tmp`, then `pwd` on macOS
- **THEN** it prints `/private/tmp`

#### Scenario: An argument
- **WHEN** the user enters `pwd x`
- **THEN** stderr shows `tarnish: pwd: too many arguments` and the last status is 1

#### Scenario: A first --
- **WHEN** the user enters `cd /usr`, then `pwd --`
- **THEN** it prints `/usr`

#### Scenario: Output that can't be written
- **WHEN** tarnish's stdout is a closed pipe and the user enters `pwd`
- **THEN** tarnish reports the write error, sets the status to 1, and keeps running

### Requirement: exit ends tarnish
`exit` SHALL end tarnish with the last status, and `exit N` SHALL end it with N wrapped into 0 to 255. N SHALL fit in a signed 64-bit number; a larger one isn't a whole number.

#### Scenario: Bare exit after a failure
- **GIVEN** the last command was `false`
- **WHEN** the user enters `exit`
- **THEN** tarnish ends with status 1

#### Scenario: A number outside 0 to 255
- **WHEN** the user enters `exit 300`
- **THEN** tarnish ends with status 44

#### Scenario: A negative number
- **WHEN** the user enters `exit -1`
- **THEN** tarnish ends with status 255

### Requirement: A bad exit argument is an error
`exit` with an argument that isn't a whole number SHALL report an error and set the status to 2. `exit` with more than one argument SHALL report an error and set the status to 1. At a terminal tarnish SHALL keep running; from a pipe it SHALL end with that status, as POSIX requires of a non-interactive shell.

#### Scenario: Not a number
- **GIVEN** stdin and stderr are terminals
- **WHEN** the user enters `exit abc`
- **THEN** stderr shows `tarnish: exit: abc: numeric argument required`, the last status is 2, and tarnish reads the next line

#### Scenario: Too many arguments
- **GIVEN** stdin and stderr are terminals
- **WHEN** the user enters `exit 1 2`
- **THEN** stderr shows `tarnish: exit: too many arguments`, the last status is 1, and tarnish reads the next line

#### Scenario: A number past 64 bits
- **WHEN** `printf 'exit 99999999999999999999\n'` is piped into tarnish
- **THEN** stderr shows `tarnish: exit: 99999999999999999999: numeric argument required`, and tarnish exits with status 2

#### Scenario: From a pipe
- **WHEN** `printf 'exit abc\necho next\n'` is piped into tarnish
- **THEN** stderr shows `tarnish: exit: abc: numeric argument required`, stdout shows nothing, and tarnish exits with status 2
