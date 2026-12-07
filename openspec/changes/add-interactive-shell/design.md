# Design

This file summarizes the three locked papers in `design/` and points into them. Where they differ, the papers win.

- `design/product.md`: what tarnish does and why, with bash, zsh and dash probed side by side.
- `design/architecture.md`: the shapes compared, the one chosen, and its invariants.
- `design/program.md`: the virtual skeleton (files, types, signatures) and the build order.

## Context

No code exists yet. A throwaway prototype (`prototype/`) built the chosen shape three times (today's scope, plus variables, plus pipes) and was checked against bash; its findings are folded into `architecture.md` as amendments A-1 and A-2. Motivation is in `proposal.md`.

## Goals / Non-Goals

**Goals:**

- Each step of a line is its own type, so a later feature changes one or two of them: text becomes words (`Line`), words become a meaning (`Command::resolve`), and a meaning runs (`Command::run`). See `architecture.md`, Decision and Structure.
- Rules live in types and lints rather than in prose: a command can't be empty, a program that wasn't found can't reach `run`, and an io error can't travel without its context. See `architecture.md`, Invariants.
- Build in four vertical slices, each runnable through the real binary. See `program.md`, Build order.

**Non-Goals:**

- Everything in `product.md`'s Non-goals: pipes, redirects, variables and the rest stay plain text.
- A workspace or library: tarnish is one binary crate (`program.md`, Rationale).

## Decisions

The full list, with what was rejected and why, is `architecture.md`'s Key decisions 1 to 13 and `program.md`'s Decisions D-1 to D-8. The ones that shape the code most:

- **Structure first, then meaning (Shape 2).** The parser produces only words, and `Command::resolve` decides what they mean. A shell decides what a word means after expansion, so variables can slot in between later. Rejected: a parser that builds typed commands (breaks on the first variable) and storing quote information nothing reads yet.
- **winnow for the grammar.** Each rule is a named parser function, so the code reads as the grammar, and a new feature is one more rule. Rejected: a hand-written character loop and nom.
- **One `AppError` with an `ErrorCode`.** The code decides the status in one table, as in Ship. It has no `From<io::Error>`, so a bare `?` on an io result doesn't compile. Rejected: an error type per step, anyhow and thiserror.
- **The `PATH` search written in tarnish,** asking the OS with `access` and always handing std a path that contains `/`. Rejected: the `which` crate (finding programs is the domain this project owns) and reading mode bits (wrong for files only another user can run).
- **Piped input read one byte at a time** from a duplicate of stdin, so a program tarnish starts reads the lines after its own (POSIX `sh`, STDIN). Rejected: std's buffered lines, which read ahead.
- **rustyline for the terminal and signal-hook for the signal guard.** At a terminal, tarnish catches SIGINT, SIGQUIT and SIGTERM with handlers that do nothing, as POSIX asks of an interactive shell; from a pipe it catches nothing. Rejected: a hand-written line editor, ctrlc (no SIGQUIT), and ignoring the signals (the program would inherit the ignore).
- **Tests:** a table test and two property tests for the grammar (round-trip, and the open-quote message), a smoke test that pipes the P1 scenarios through the real binary in CI, and throwaway probes against bash for everything else (`program.md`, D-1 and D-8).

## Risks / Trade-offs

From `architecture.md`, Risks and unknowns:

- [rustyline's rough edges: a key pressed during its cursor-position question is lost, the prompt always uses `/dev/tty`, more than 1024 open files crash it on macOS, and a line typed ahead for a program goes to tarnish] → listed in the README; each is rustyline's to fix.
- [One read per byte on piped input] → bash reads a pipe the same way, and the scripts tarnish gets are short.
- [Pipes and redirects will change `run`] → expected: the prototype showed `run` splitting into start and wait, while `resolve` stays as it is.
- [Builtins inside a future pipeline] → bash and zsh disagree, so the choice is left for when pipes are built.

## Migration Plan

None: tarnish is new. Before slice 1, the prototype is committed to a throwaway branch and kept out of the main branch.
