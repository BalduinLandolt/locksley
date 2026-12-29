# 0018. The tools reject reserved prefixes, and proc-macro2 has no upper bound

Status: accepted (2026-12-29)

## Context

`locksley fmt` lexes files with `proc-macro2`'s fallback lexer, which changes in patch
releases. Since 1.0.110 it rejects a name glued to `#` or a quote (`section#main`, `p#"x"`), as
rustc does since edition 2021. `cargo install locksley-cli` ignores `Cargo.lock`, so users had
such a version while the tests ran with 1.0.107 (#83).

## Decision

- **An id glued to the name or class before it is an error in the tools**, with the way out in
  the message: a space before the `#`. Only editions before 2021 compile it. `p #"x"` and
  `p # "x"` stay supported. Rejected: inserting the space before lexing, a second lexer for
  code that does not compile.
- **The message also names the other likely cause**, a string that is not closed before it, or
  single quotes around a string. The space alone would not help there.
- **No upper bound on `proc-macro2`.** A bound in `locksley-syntax` would reach every app
  through `locksley-macros`.
- **Only `locksley-fmt` requires 1.0.113**, so that every install behaves the same. The parser
  and the macros keep the lower minimum: the macros get rustc's tokens.
- **The tools are tested monthly with the newest dependencies** (`just test-newest-deps`), all
  of them, as `cargo install` resolves them. Not on PRs: a PR never fails for a release it did
  not cause ([0017](0017-generated-tests.md)).
- **The self-check keeps its own rules for glued tokens** (`fmt/src/joins.rs`): the lexer still
  reads `##` and `#"a"`, which rustc rejects in edition 2024.

## Consequences

- A file with `m!('a"s")` is refused, although rustc accepts it: `proc-macro2` does not lex it.
  The space helps there too.
- `k#main` is still formatted, although rustc rejects it: 1.0.113 reads `k#` as a keyword
  prefix. No HTML element is called `k`.
- A lexer change can stay unnoticed for up to a month.
- No test runs with the oldest `proc-macro2` that `locksley-syntax` allows.
