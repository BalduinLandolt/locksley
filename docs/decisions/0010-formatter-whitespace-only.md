# 0010. The formatter changes only whitespace

Status: accepted (2026-12-19, extended 2026-12-20 and 2026-12-29; recorded 2026-12-20, when the repository was created)

## Context

A template formatter that can change tokens can change what a page renders, and one
that rewrites everything fights authors over line breaks in text. Templates also sit
inside Rust code that rustfmt formats, and may not compile while being edited.

## Decision

- `locksley-fmt` changes only whitespace between template tokens and where comments
  sit. It never adds, removes or reorders a token, never touches bytes outside the
  replaced `{ .. }` groups, keeps every comment and prints Rust code inside templates
  verbatim (only its continuation indent moves).
- It never reorders, not even an element head that breaks 0005: fixes that move tokens
  belong to `locksley check --fix`.
- A run of text literals and splices keeps the author's line breaks; it is broken only
  where a line would exceed the width.
- A space before a `.` in a `data-` name stays, as one space: the `.` is part of the name,
  and the space is the only sign that a class was meant.
- The value of an element's last attribute, a splice or a string that spans lines, overflows
  as in rustfmt instead of wrapping the head, where its first line and its last line with
  what follows it fit.
- Every result is checked: it parses, has the same tokens and comments, and formats to
  itself. When the check fails, the template is left unchanged and reported as an
  internal error.
- It parses templates that do not compile (semantic checks are not run).

## Consequences

- Formatting cannot change rendered output, so it is safe to run on save and in CI.
- A failing self-check is a printer bug: the fix goes into the printer, never into a
  weaker check.
- Some layouts stay as the author wrote them (text runs, a space before a `.` in a
  `data-` name), which a lint may then report.
