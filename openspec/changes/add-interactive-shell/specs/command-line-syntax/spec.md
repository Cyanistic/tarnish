# Spec Delta

## Purpose

How tarnish turns one line of input into words: blanks, quotes and backslashes follow bash's rules, and every character tarnish gives no meaning to stays plain text.

## ADDED Requirements

### Requirement: Blanks separate words
Unquoted spaces and tabs SHALL separate words. The first word SHALL be the command and the rest its arguments, in order.

#### Scenario: A command with arguments
- **WHEN** the user enters `ls -la /tmp`
- **THEN** the command is `ls` and its arguments are `-la` and `/tmp`

#### Scenario: Runs of blanks
- **WHEN** the user enters `printf '[%s]'   a	b` with several spaces and a tab between words
- **THEN** `printf` receives the arguments `[%s]`, `a` and `b`, and prints `[a][b]`

### Requirement: A blank line runs nothing
A line that is empty or holds only spaces and tabs SHALL run nothing and SHALL leave the last status unchanged.

#### Scenario: Empty line after a failure
- **GIVEN** the last status is 1
- **WHEN** the user enters an empty line, then a line of spaces
- **THEN** nothing runs and the last status is still 1

### Requirement: Single quotes keep every character
Between single quotes, every character SHALL be taken literally, including backslashes, double quotes and blanks.

#### Scenario: Blanks and backslashes inside single quotes
- **WHEN** the user enters `printf '[%s]' 'x y' 'single\n'`
- **THEN** it prints `[x y][single\n]`

### Requirement: Double quotes keep characters except escaped ones
Between double quotes, every character SHALL be taken literally, except that a backslash before `"`, `\`, `$` or `` ` `` SHALL be removed and the character after it kept. Before any other character, the backslash SHALL stay.

#### Scenario: Escapes that are removed
- **WHEN** the user enters `printf '[%s]' "q\"z" "back\\slash" "dollar\$" "tick\`"`
- **THEN** it prints ``[q"z][back\slash][dollar$][tick`]``

#### Scenario: A backslash that stays
- **WHEN** the user enters `printf '[%s]' "a\b"`
- **THEN** it prints `[a\b]`

### Requirement: A backslash outside quotes escapes the next character
Outside quotes, a backslash SHALL be removed and the character after it taken literally, including a blank or a quote.

#### Scenario: An escaped space and an escaped letter
- **WHEN** the user enters `printf '[%s]' e\ f x\ay`
- **THEN** it prints `[e f][xay]`

### Requirement: Adjacent pieces form one word
Quoted and unquoted pieces with no blank between them SHALL form one word. A word made only of quotes, such as `''` or `""`, SHALL be an empty argument.

#### Scenario: Mixed quoting in one word
- **WHEN** the user enters `printf '[%s]' "two  spaces" 'single quoted' a"b c"d ''`
- **THEN** it prints `[two  spaces][single quoted][ab cd][]`

### Requirement: Characters without a meaning are plain text
Every character other than blanks, quotes and backslashes SHALL be ordinary text, including `|`, `&`, `;`, `<`, `>`, `(`, `)`, `$`, `` ` ``, `*`, `?`, `[`, `~` and `#`.

#### Scenario: A pipe character is an argument
- **WHEN** the user enters `ls | wc`
- **THEN** `ls` runs with the arguments `|` and `wc` and reports both as missing files

#### Scenario: A dollar sign is not expanded
- **WHEN** the user enters `echo $HOME`
- **THEN** it prints `$HOME`

#### Scenario: A tilde is not expanded
- **WHEN** the user enters `cd ~`
- **THEN** stderr shows `tarnish: cd: ~: No such file or directory`

### Requirement: An unclosed quote is an error
A line that ends inside a quote SHALL run nothing, SHALL report `tarnish: unclosed single quote` or `tarnish: unclosed double quote` on stderr, and SHALL set the last status to 2. From a pipe, tarnish SHALL then exit (see piped-input).

#### Scenario: Unclosed single quote
- **WHEN** the user enters `echo 'abc`
- **THEN** nothing runs, stderr shows `tarnish: unclosed single quote`, and the last status is 2

#### Scenario: Unclosed double quote
- **WHEN** the user enters `echo "abc`
- **THEN** nothing runs, stderr shows `tarnish: unclosed double quote`, and the last status is 2

### Requirement: A backslash at the end of a line is dropped
A lone backslash that is the last character of a line, one no other backslash escapes, SHALL be dropped. tarnish has no continuation lines.

#### Scenario: Trailing backslash
- **WHEN** the user enters `echo abc\`
- **THEN** it prints `abc`

#### Scenario: An escaped backslash at the end
- **WHEN** the user enters `echo abc\\`
- **THEN** it prints `abc\`
