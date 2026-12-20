# 0004. Id-reference attributes take ids

Status: accepted (2026-12-19; recorded 2026-12-20, when the repository was created;
revised 2026-12-20 by [0011](0011-value-checks.md))

## Context

Attributes such as `for`, `aria-labelledby` or `popovertarget` name other elements by
id. Written as strings they escape the id check of 0003, and a renamed id breaks them
silently.

## Decision

- Single-id attributes (`for`, `list`, `form`, `popovertarget`, `commandfor`,
  `aria-activedescendant`, `aria-errormessage`, `aria-details`) take `#name`, `# "x"`
  or a value of type `IdRef` (`(expr)`, `[option]`; sealed, an `Id` or a reference to
  one). Never a string literal.
- List-valued attributes (`aria-labelledby`, `aria-describedby`, `aria-controls`,
  `aria-owns`, `headers`, `itemref`) also take a list of two or more ids in
  parentheses, `(#a #b # "c" #(x))`, or an `IdRefList` value (`[Id; N]`, `&[Id]`,
  `Vec<Id>`; an empty one omits the attribute).
- `attr=#x` is always exactly one id. A `(..)` whose first token is `#` is a list, any
  other is a splice. A list of one is an error.
- Both attribute tables live only in `locksley_syntax::names`.

## Consequences

- A forgotten list bracket (`aria-labelledby=#a #b`) cannot silently turn `#b` into the
  element's id; with 0005 it is an ordering error whose help shows the list.
- The parser accepts the list form on any attribute; `check` rejects it where it does
  not belong, so the formatter handles both.
