# 0009. Id families

Status: accepted (2026-12-20; recorded 2026-12-20, when the repository was created;
revised 2026-12-20 by [0011](0011-value-checks.md) and 2026-12-30 by
[0021](0021-cli-check.md))

## Context

Many ids are computed: one per row, per record, per action (`book-42`,
`user-7-access`). As strings they escape the id check of 0003, although server patches
and id references target them.

## Decision

- `ids!` declares families with typed holes anywhere, written as they render:
  `book-(i64)`, `user-(i64)-access`, `row-(&'static str)-(i64)`. Templates write
  `#book-(id)` in element ids, id references, id lists and `js!`; Rust code writes
  `id!{book-(id)}` (braces, because rustfmt rewrites `id!(..)` and `id![..]`).
- Parts are integers and `&'static str` keys; the part trait is sealed. At most four
  holes; more is an error whose help points to `Id::new(&format!(..))`.
- One `Copy` `Id` type for fixed and family ids, without allocation and without
  `as_str`; `Display`, `Eq` and `Hash` go by the rendered text.
- Generated function names join segments with `_` and write a hole as `_` (`book__`,
  `user___access`), injective under the family shape rules (so the parts have no `_`, which fixed ids may
  have, [0027](0027-names-with-underscores.md)); the scheme lives in
  `locksley_syntax::names`.
- A family's function must return an `Id` (sealed `FamilyId`, [0011](0011-value-checks.md)).
- `#(expr)` stays permissive (strings compile, escaped; markup does not, 0011), per 0002. The `strict-values`
  feature makes it, the block form `#{ .. }` and `js!`'s `#(expr)` take only an `Id`.
- No compile-time overlap error between families: overlap is a lint
  (`id_family_overlap`), and so are a string id (`id_from_string`) and a splice of a family's
  function (`#(id::book__(x))`, `family_splice`).

## Consequences

- `Id` constants are not `match` patterns (manual `PartialEq`).
- rustc's "similar name" help on a misspelled family suggests an invalid form; the
  macro adds a note. A wrong hole count reads "cannot find function".
- `ids!` generates `pub(crate)` items, so ids and families are not shared across crates
  yet.
