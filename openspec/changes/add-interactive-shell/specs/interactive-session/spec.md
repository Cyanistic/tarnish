# Spec Delta

## Purpose

Using tarnish at a terminal: the prompt it shows, editing a line and recalling earlier ones, what Ctrl-C, Ctrl-\ and Ctrl-D do at the prompt and while a program runs, the signals it survives, and lines typed ahead or pasted.

## ADDED Requirements

### Requirement: The prompt shows where the user is
When stdin and stderr are both terminals, tarnish SHALL show a prompt before each line: the current directory, with `$HOME` and anything below it written from `~`, then `$ `. When the last status isn't 0, ` [N]` SHALL sit between them. A `HOME` of `/`, or an empty one, SHALL NOT be written as `~`.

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
When stdin and stderr are both terminals, ← and → SHALL move within the line, and ↑ and ↓ SHALL step through lines entered earlier in the same session. The last 500 lines SHALL be kept, repeats included. Nothing SHALL be saved between sessions.

#### Scenario: Recalling a line
- **GIVEN** the user entered `ls -la` earlier in the session
- **WHEN** they press ↑
- **THEN** `ls -la` is back on the line, and ← and → move the cursor within it

#### Scenario: A new session
- **GIVEN** a previous tarnish session has ended
- **WHEN** the user starts tarnish and presses ↑
- **THEN** no earlier line appears

#### Scenario: A repeated line
- **GIVEN** the user entered `echo a`, `echo a` and `echo b`
- **WHEN** they press ↑ three times, then ↓
- **THEN** `echo a` is on the line, because both copies were kept

### Requirement: Ctrl-C at the prompt drops the line
Ctrl-C at the prompt SHALL drop the line being typed and show a fresh prompt, leaving the last status unchanged.

#### Scenario: A half-typed line
- **GIVEN** the last status is 0 and the user has typed `ls -l`
- **WHEN** they press Ctrl-C
- **THEN** the line is dropped and a fresh prompt appears without `[N]`

### Requirement: Ctrl-C while a program runs reaches the program
Ctrl-C while a program runs SHALL reach the program. tarnish SHALL keep running and show the prompt once the program ends. The same SHALL hold for Ctrl-\.

#### Scenario: Interrupting sleep
- **GIVEN** `sleep 30` is running
- **WHEN** the user presses Ctrl-C
- **THEN** `sleep` stops and tarnish shows its prompt with `[130]`

#### Scenario: Quitting sleep
- **GIVEN** `sleep 30` is running
- **WHEN** the user presses Ctrl-\
- **THEN** `sleep` stops and tarnish shows its prompt with `[131]`

### Requirement: An interactive tarnish survives SIGINT, SIGQUIT and SIGTERM
When stdin and stderr are both terminals, tarnish SHALL survive SIGINT, SIGQUIT and SIGTERM, as POSIX `sh` requires of an interactive shell, while the program it runs gets each signal's default action.

#### Scenario: kill at the prompt
- **GIVEN** tarnish is waiting at its prompt
- **WHEN** it gets SIGTERM, then SIGQUIT, from `kill`
- **THEN** it keeps running and runs the next line typed

### Requirement: Each program gets a blocking stdin
At a terminal, before reading each line, tarnish SHALL switch stdin back to blocking reads, as POSIX `sh` requires, so a program that left it nonblocking doesn't break the next one.

#### Scenario: A program leaves stdin nonblocking
- **GIVEN** stdin and stderr are terminals
- **WHEN** one program switches stdin to nonblocking and exits, and the next program checks it
- **THEN** the next program finds stdin blocking

### Requirement: Lines typed ahead or pasted all run
At a terminal, keys typed while a program runs SHALL wait for the next prompt, and lines pasted together SHALL run one after another, as if typed.

#### Scenario: Typing during sleep
- **GIVEN** `sleep 1` is running
- **WHEN** the user types `echo one` and `echo two`, each followed by Enter
- **THEN** both run once `sleep` ends, printing `one` and then `two`

#### Scenario: Pasting two lines
- **GIVEN** tarnish is waiting at its prompt
- **WHEN** the user pastes `echo one` and `echo two` as two lines
- **THEN** `one` and then `two` are printed, each by its own command

### Requirement: Ctrl-D on an empty line exits
Ctrl-D on an empty line SHALL write `exit` to stderr and end tarnish with the last status, as `exit` with no argument does.

#### Scenario: Ctrl-D after a failure
- **GIVEN** the last command was `false`
- **WHEN** the user presses Ctrl-D on an empty line
- **THEN** stderr shows `exit` and tarnish ends with status 1
