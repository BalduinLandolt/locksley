# 0002. Strict about names, permissive about values

Status: accepted (2026-12-20; recorded 2026-12-20, when the repository was created; amended
2026-12-28, 2026-12-30)

## Context

Locksley is meant to be a public library. Some checks are certain (a misspelled class,
an unknown Datastar attribute, a wrong element order); others concern values whose
legitimate uses vary between projects (a string as an element id, a URL from a string).
Making every value check a compile error would lock out adopters; making none would
leave applications that want them without a way to opt in.

## Decision

- Locksley is strict about syntax and names it can check: those are compile errors.
- It is permissive about values adopters need: they compile, and are escaped or checked
  at render time.
- Projects opt into more strictness:
  - through lint levels (`locksley check`, `locksley.toml`, `-D warnings`), for checks
    that can be approximated from syntax;
  - through the `strict-values` feature, for value checks that need types (an element
    id must be an `Id`; with the planned value checks, URL attributes take only
    literals and routes). Only an application enables it.
- A new strictness about values is a lint first. The exception is a place where any string
  runs as code: event handler attributes ([0011](0011-value-checks.md)), `script` and `style`
  ([0015](0015-raw-text.md)).
- A new check that rejects only a spelling, in a template that would render correctly, is a lint
  unless there is a reason against it ([0019](0019-complexity.md), question 2).

## Consequences

- `strict-values` only removes trait impls; it never changes what a template renders.
- Cargo unifies features, so a library built on Locksley must not enable
  `strict-values`: it would bind every user of that library. The docs say so.
- Locksley's own tests run with and without `strict-values`; the book shows the
  permissive defaults and marks the strict forms.
