# 0028. `locksley migrate` converts one template at a time

Status: accepted (2026-12-31)

## Context

Most of the way from Maud to Locksley is mechanical, and an app has hundreds of templates (#9).
The feature `maud` lets both kinds stand in one app ([0025](0025-maud-to-html.md)). Some templates
compile in both libraries and render differently, and only while one is converted does anything know
that it was Maud's.

## Decision

- **The unit is one macro call.** `migrate PATH:LINE` converts the templates that start there, and
  those nested in them, to `locksley::html!`; the rest of the file stays. It prints them, or
  replaces them with `--write`, also when errors are left. Rejected: converting files or a
  workspace with their imports and types, where every rule about types was a guess.
- **A line is the user's word that the template is Maud's.** A path without a line takes only what
  is visibly Maud's (`maud::html!`, a `use`) and lists the rest. `find.rs` decides this for all
  commands, also for a bare call inside a template.
- **It is read as Maud first.** In `data-indicator:busy .card` Maud ends the name at the `.`, so
  `.card` is moved to the front before the template is read as Locksley's. If an error keeps it
  from being moved, the template is not converted.
- **The repairs are the fixes of `check`**, next to their errors: literal ids, classes and id
  references. Fixes that write names nothing checks are `unchecked`: quoted names, and the block
  of `class={ .. }` kept whole as `.{ .. }`. `migrate` applies them, since Maud did not check the
  names either; `check --fix` does not, since there the name can be a typo.
- **What renders differently is reported**: a warning where the syntax shows it, one note for all
  places where it depends on a value, and one for blocks whose code runs earlier than before
  because classes and ids come first. The book lists the forms in "Same code, other HTML", the only
  such list.
- **No code is written that depends on a type** (`.into()`, `Id::new(..)`): rustc finds these places.
- **No `TODO` comments** in the app's code. What is left is an error at its place.
- **Left out**: safe fixes for three rare forms (a partly quoted Datastar name, upper case in
  `data-Show`, `=""` on an attribute that takes no value: 2, 1 and 1 places in three apps), and a
  fix where the head has a second class or id, since the browser takes the first of two attributes.

What it costs ([0019](0019-complexity.md)): a command with a mode of its own (Maud's reading of
names). The order in which a head's code runs stands in the code generation and in `order.rs`, and
the search for the first text of a `pre` in the code generation and in `differences.rs`; the tests in
`generated-tests` render a corpus with both libraries and notice when they part. The warnings about
`script`, `srcdoc`, conditional classes and moved blocks had no real case in the apps; they stay
because the change would be silent.

## Tried on three existing apps

All files at once, with `--write`. No template was refused, the result passes `locksley fmt --check`,
and a second run converts nothing.

| | First app | Second app | Third app |
|---|---|---|---|
| Templates converted, without nested ones | 154 | 1058 | 560 |
| Errors left without `datastar` | 0 | 7 | 0 |
| Errors left with `datastar` | 7 | 69 | 10 |
| Heads with a moved block that is reported | 0 | 4 | 0 |
| Time | 2 s | 20 s | 6 s |

- Without `datastar`, the errors left are 6 event handlers with a splice and one computed list of ids.
  With it, nearly all others are strings that hold JavaScript.
- The first app was compiled without `datastar`, with and without its own features. With only the
  dependency added, rustc reports 182 places that expect Maud's `Html`, 36 missing ids and 7 values
  (5 strings as id references, 2 as CSS). Importing from `locksley` instead of `maud` in its 17 files
  resolves the first kind. With 20 declared ids and the 7 values repaired it compiles, and its 268
  tests (278 with all features) pass as before.
- The other two are on Maud 0.27, whose template syntax is the same. They were not compiled.

## Consequences

- An app that stays between the two libraries needs the feature `maud`. Without it, types with Maud's
  `ToHtml` and `Display` render other HTML and nothing says so. The report ends with a reminder, and
  the how-to gives the order in which to remove Maud.
- Not seen: `use locksley as maud`, a renamed `html_lazy`, a `cfg` inside `cfg_attr`, and a renamed
  macro behind a path (`crate::m!`).
- `check --fix` takes a bare `html!` from a prelude for Locksley's, and can write `for=#x` there, which
  Maud rejects: a compile error, not a silent change.
- `line!()` in a splice changes when lines move, which is not reported.
- Names inside a kept block are unchecked, and the report does not list them.
- With `strict-values`, an id from a kept block (`#{ .. }`) does not compile.
- A template of Locksley's around a converted one, or after it on its line, is not formatted with it.
