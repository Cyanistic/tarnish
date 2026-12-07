# Spec Delta

## Purpose

The one format every error tarnish reports uses, so a user can always tell what failed, on what, and why.

## ADDED Requirements

### Requirement: Errors name what failed, on what, and why
Every error tarnish reports SHALL go to stderr as `tarnish: `, then the builtin's name when a builtin failed, then the path or command involved, then the reason. A reason that comes from the operating system SHALL be the error's standard short description, such as `No such file or directory`, with nothing appended.

#### Scenario: A builtin error
- **WHEN** the user enters `cd /nope`
- **THEN** stderr shows exactly `tarnish: cd: /nope: No such file or directory`

#### Scenario: A command error
- **WHEN** the user enters `nosuchcmd`
- **THEN** stderr shows exactly `tarnish: nosuchcmd: command not found`, and stdout shows nothing

### Requirement: Input that can't be read ends tarnish
When reading input fails, at a terminal or from a pipe, tarnish SHALL report `tarnish: reading input: ` with the OS's reason and exit with status 128, as POSIX requires.

#### Scenario: stdin is a folder
- **WHEN** tarnish runs with stdin redirected from `/tmp`
- **THEN** stderr shows exactly `tarnish: reading input: Is a directory`, and tarnish exits with status 128

### Requirement: Piped input adds no line numbers
Errors from piped input SHALL use the same format as at a terminal, with no line number added.

#### Scenario: An error on the third line of a script
- **WHEN** `printf 'true\ntrue\nnosuchcmd\n'` is piped into tarnish
- **THEN** stderr shows exactly `tarnish: nosuchcmd: command not found`
