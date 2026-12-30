# 0001. Design baseline

Status: accepted (2026-12-19; recorded 2026-12-20, when the repository was created; amended
2026-12-30)

## Context

Maud's `html!` is a well-known, compact template syntax for Rust, but it checks nothing
about what a template means: class and id names are free strings, attribute names know
nothing of Datastar, and splices accept any `ToHtml`. An application that wants those
checks ends up with test-time tables and noisy constant splices
(`div.(class::BOOK_LIST)`). People and coding agents already know Maud's syntax.

## Decision

- Locksley is an independent library derived from Maud 0.28 (runtime, grammar, test
  suite; MIT OR Apache-2.0, attributed in `NOTICE`). No upstream sync and no promise
  that Maud templates or implementations of Maud's traits keep working. The runtime
  keeps Maud 0.28's names (`ToHtml`, `Html`, `Html::from_already_escaped`).
- The syntax stays close to Maud on purpose. Maud's `@if`, `@for`, `@match`, `@let`
  stay; whitespace between text and splices is handled as in Maud.
- One parser for every consumer: `locksley-syntax` holds the AST, the parser with error
  recovery (rust-analyzer keeps working inside a template with a syntax error), the
  lossless printer and the check pass. The macro, the formatter and the CLI all use it.
- Agent friendliness is a design goal. Habits from Maud that would pass unchecked
  (string-literal ids and Datastar values) are errors with the fix; a habit that renders
  correctly (`.(class::X)`) is a lint ([0021](0021-cli-check.md)). Every error
  names the problem, the valid options and an example. Checks surface in `cargo check`
  and rust-analyzer, not only in tests. One form per thing; a new check that enforces only
  the preferred form is a lint ([0019](0019-complexity.md), question 2).
- Strict HTML (element and attribute names against the spec) lives only in the CLI
  (`locksley check --strict-html`). The macro has no strict-HTML mode and no config.
- Not doing: angle-bracket (JSX-like) syntax, control flow as components (`<Show>`,
  `<For>`), client-side reactivity, islands, WebAssembly.

## Consequences

- Moving from Maud is a path change (`maud::` to `locksley::`) plus the class, id and
  ordering rules (book: "Coming from Maud"). A `maud` feature bridges the two runtimes
  for a gradual conversion.
- `locksley-syntax` never depends on the compiler's `proc_macro`, and semantic checks
  stay out of the parser, so tools can parse templates that do not compile.
- The macro reads no files and has no configuration; anything project-specific comes
  from modules the app provides or from the CLI's config.
