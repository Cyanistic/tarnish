# Spec Delta

## Purpose

Using tarnish at a terminal: the prompt it shows, editing a line and recalling earlier ones, and what Ctrl-C and Ctrl-D do at the prompt and while a program runs.

## ADDED Requirements

### Requirement: The prompt shows where the user is
When stdin and stderr are both terminals, tarnish SHALL show a prompt before each line: the current directory, with `$HOME` and anything below it written from `~`, then `$ `. When the last status isn't 0, ` [N]` SHALL sit between them.

#### Scenario: Inside home
- **GIVEN** the current directory is `$HOME/src` and the last status is 0
- **WHEN** tarnish waits for a line
- **THEN** the prompt is `~/src $ `

#### Scenario: Home itself
- **GIVEN** the current directory is `$HOME`
- **WHEN** tarnish waits for a line
- **THEN** the prompt is `~ $ `

#### Scenario: Outside home after a failure
- **GIVEN** the current directory is `/private/tmp` and the last status is 127
- **WHEN** tarnish waits for a line
- **THEN** the prompt is `/private/tmp [127] $ `

#### Scenario: stderr sent to a file
- **GIVEN** stdin is a terminal and stderr goes to a file
- **WHEN** tarnish starts
- **THEN** it shows no prompt and reads lines as it reads a pipe, as POSIX `sh` requires

### Requirement: Lines can be edited and recalled
When stdin and stderr are both terminals, ← and → SHALL move within the line, and ↑ and ↓ SHALL step through lines entered earlier in the same session. Nothing SHALL be saved between sessions.

#### Scenario: Recalling a line
- **GIVEN** the user entered `ls -la` earlier in the session
- **WHEN** they press ↑
- **THEN** `ls -la` is back on the line, and ← and → move the cursor within it

#### Scenario: A new session
- **GIVEN** a previous tarnish session has ended
- **WHEN** the user starts tarnish and presses ↑
- **THEN** no earlier line appears

### Requirement: Ctrl-C at the prompt drops the line
Ctrl-C at the prompt SHALL drop the line being typed and show a fresh prompt, leaving the last status unchanged.

#### Scenario: A half-typed line
- **GIVEN** the last status is 0 and the user has typed `ls -l`
- **WHEN** they press Ctrl-C
- **THEN** the line is dropped and a fresh prompt appears without `[N]`

### Requirement: Ctrl-C while a program runs reaches the program
Ctrl-C while a program runs SHALL reach the program. tarnish SHALL keep running and show the prompt once the program ends.

#### Scenario: Interrupting sleep
- **GIVEN** `sleep 30` is running
- **WHEN** the user presses Ctrl-C
- **THEN** `sleep` stops and tarnish shows its prompt with `[130]`

### Requirement: Ctrl-D on an empty line exits
Ctrl-D on an empty line SHALL write `exit` to stderr and end tarnish with the last status, as `exit` with no argument does.

#### Scenario: Ctrl-D after a failure
- **GIVEN** the last command was `false`
- **WHEN** the user presses Ctrl-D on an empty line
- **THEN** stderr shows `exit` and tarnish ends with status 1
