# 0003. Literal classes and ids compile to app constants

Status: accepted (2026-12-19; recorded 2026-12-20, when the repository was created;
revised 2026-12-30 by [0021](0021-cli-check.md) and
[0027](0027-names-with-underscores.md))

## Context

Classes and ids tie templates to CSS, to JavaScript and to server patches that target
an element by id. As free strings, a typo fails silently. Checking them needs the list
of valid names, which only the application has (its CSS, its own declarations), and a
proc macro that reads files is fragile (rebuild tracking, paths).

## Decision

- `.book-list` compiles to a reference to `class::BOOK_LIST`, `#page-title` to
  `id::PAGE_TITLE`, resolved where the template is written (any `class` or `id` module
  in scope). The rendered text stays the literal.
- The naming rule: a checked name matches `[a-z][a-z0-9_-]*`; its constant is the name
  upper-cased with `-` as `_` and `_` as a middle dot, U+00B7 (`card__title` is
  `CARD··TITLE`). It lives in one place, `locksley_syntax::names`.
  Names with `_`: [0027](0027-names-with-underscores.md).
- The macro reads no files. The app generates `class` (for example from its CSS in
  `build.rs`) and declares ids with `locksley::ids!` in a module named `id`.
- Dynamic values keep the splice forms `.(expr)` and `#(expr)`. A quoted name (`."x"`,
  `# "x"`) is the unchecked escape hatch; the space after `#` is needed because Rust
  2024 reserves `#"`.
- `id="x"` and `class="x"` are errors whose help shows the literal form. Splicing a constant
  (`.(class::X)`, `#(id::X)`) compiles and renders the same; the lint `constant_splice`
  (`deny` by default) reports it.

## Consequences

- A misspelling is rustc's "cannot find value" error at the name. An unused constant is
  a `dead_code` warning, so dead CSS classes stay detectable.
- rustc's "similar name" help shows the constant's spelling (`.BOOK_LIST`); the docs say
  to write the name as in the CSS.
- Each literal adds one `const _: () = check_class(..)` item, so a constant whose value
  differs from its name is an error too. Static templates stay constants.
