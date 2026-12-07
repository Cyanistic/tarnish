# tarnish

tarnish is a small interactive shell in Rust. It runs any program on `PATH` and has the builtins `cd`, `pwd` and `exit`. It's a take-home exercise, so its real audience is an experienced Rust developer reading the code cold before talking it through with Cyan. Everything here serves that cold read: code that is obvious on first pass, a design whose next steps are visible, and no part Cyan couldn't explain.

## Scope

The depth goes into how tarnish is built, not into how much it does. Its types leave room for what a shell would grow next, like pipes, redirects and variables, so each can slot in later without reshaping what exists. Until one does, its characters are ordinary text in an argument, the same way bash treats any character it gives no meaning to. That way adding a feature is the whole change, with nothing to tear out first.

## Own the domain, rent the mechanisms

Here the domain is what the exercise is about: the command-line grammar, finding programs on `PATH`, running them, and the builtins. That's the code the reviewer came to read, so it stays in tarnish even where a crate could answer it, like a `which` crate for PATH lookup. What sits underneath or around it, such as line editing, comes from std or from a crate that earns its place.

## Behaving like a shell

POSIX's shell standard (`sh` and the Shell Command Language chapter, https://pubs.opengroup.org/onlinepubs/9799919799/) has the first word on how tarnish behaves, read from the spec rather than recalled. Where POSIX leaves a case unspecified or up to the implementation, tarnish behaves like the established shells wherever they agree, since people type into it with bash habits: bash is the reference, with zsh and dash as second opinions, probed rather than recalled. Where those disagree too, the choice is Cyan's. POSIX decides how what tarnish does behaves, not what it does: a feature POSIX requires that the product paper leaves out, like `cd -` or the logical `pwd`, stays out.

## Errors

An error is only as useful as what it names. `No such file or directory` alone doesn't say which file or what tarnish was doing with it, so every error the user sees carries the operation and the path or command. In Rust that context is gone once an io error travels up through a bare `?`, so it's attached where the error happens.

## Writing code

Before writing or changing Rust, read `docs/agents/code.md`: how types and enum variants are shaped, naming defaults and special cases, errors and results, and Unix-only code.

## Tests

The lexer and parser carry permanent table-driven tests, because quoting bugs look right on screen: `a"b c"d` splitting into two arguments is easy to miss by eye. One permanent smoke script pipes the basic scenarios through the real binary in CI, since CI is the only place Linux runs; it can't see anything that needs a terminal, like the prompt or keys. Everything else is checked through the front door, by piping a throwaway script into the real binary:

```sh
printf 'pwd\ncd /tmp\npwd\nexit 3\n' | tarnish; echo "status $?"
```

## Platforms

tarnish is a Unix shell for macOS and Linux. Cyan works on a Mac and CI is where Linux runs, so anything checked locally is unverified on Linux until CI passes. Report it that way rather than reaching for containers or VMs.

## Openspec papers

Locked openspec papers are the contract for what gets built. A question a paper leaves open is Cyan's to settle, and the code leaves it unsettled until he does.

## Public repository

Everything committed is public, including openspec papers, this file and commit messages, so committed text stays about the shell. The people, company and interview behind the exercise live in the agent's private memory for this project.

## README

The README is Cyan's own write-up, in his voice: what tarnish does, how it's designed, and what he'd add next. It's the first thing a reviewer reads, so it stays short (about 600 words) and moves with the code. A change to visible behavior updates the README only where it changes something the README already says. Its details and edge cases go in the specs, which the README links.
