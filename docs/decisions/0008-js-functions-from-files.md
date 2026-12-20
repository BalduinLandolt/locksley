# 0008. JS functions from files, checked through generated stubs

Status: superseded by [0012](0012-js-stubs.md) (2026-12-20); accepted 2026-12-20, recorded when
the repository was created

## Context

Logic that does not fit `js!` (0007) needs a home that is still checked from the
templates: function names and arity should be compile errors, and an unused function
should be noticed, as for CSS classes.

## Decision

- The app's JS functions live in a directory of ES modules, each export
  `export function name(ctx, a, b) { .. }` (the context parameter is required),
  registered as Datastar actions by one entry module and called in `js!` as
  `@name(..)`.
- `locksley-build`, a library for the app's `build.rs`, parses the files with oxc (no
  Node), fails on syntax errors and rejected forms (`async`, generators, non-ASCII or
  reserved names), and writes one Rust stub per export with its arity and the kinds from
  JSDoc (`{number}`, `{string}`, `{boolean}`, `{*}`; contradictions are errors). The
  app includes the file in a module `action`.
- `locksley-build` is the only crate on oxc and depends on no other Locksley crate. oxc
  is pinned with `=` (its crates release together) to a version whose MSRV fits the
  workspace's `rust-version`.

## Consequences

- An unknown function, a wrong arity or a wrong argument kind is a rustc error in the
  template; an unused export is `dead_code`.
- The stub text must match what `js!` expands `@name(..)` to and stay rustfmt-clean;
  JSDoc becomes one line of plain doc text.
- oxc's exact pins and its MSRV constrain Locksley's MSRV policy and the dependency
  updates of an app that shares crates with oxc.
