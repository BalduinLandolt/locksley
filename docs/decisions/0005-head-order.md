# 0005. Ids and classes before named attributes

Status: accepted (2026-12-19; recorded 2026-12-20, when the repository was created;
revised 2026-12-30 by [0021](0021-cli-check.md))

## Context

Maud allows `#id`, `.class` and named attributes in any order. Two Locksley rules made
that ambiguous: a `.` continues a Datastar name (`data-on:input__debounce.300ms`,
`data-bind:form.title`), so a class written after such an attribute read as part of the
name; and `attr=#x` is exactly one id (0004), so `aria-labelledby=#a #b` silently made
`#b` the element's id.

## Decision

An element's `#id` and `.class`es come before its named attributes:
`p #intro .lead title="x" {}` compiles, a `#` or `.` after the first named attribute
does not. The error names the misplaced items and the attribute they follow, and its
help shows the reordered element when that is a valid template (not with two ids, or
several ids after `attr=#x`). On a list-valued attribute the help shows the list form.

## Consequences

- A `.` after a modifier or a key of a `data-` name always belongs to that name; no
  quotes and no guessing rules are needed.
- The rendered order is unchanged (classes, the id, then named attributes).
- The rule is enforced in `check`, not in the parser. The formatter keeps the author's
  order and never reorders (0010); `locksley check --fix` does, where the help shows the
  reordered element.
