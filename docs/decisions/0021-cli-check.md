# 0021. `locksley check`: lints with levels in the CLI

Status: accepted (2026-12-30)

## Context

Some findings about a template are certain but only a matter of style (`.(class::X)` instead
of `.x`, #41), others are guesses from the source (an id built from a string). Neither should
stop a build ([0002](0002-strictness-rule.md)), and the macro cannot report warnings on
stable Rust.

## Decision

- **`locksley check` reports what the macros reject and the lints.** A lint has a level
  (`allow`, `warn`, `deny`) from the registry, then `[lints]` in the nearest `locksley.toml`,
  then `-W`, `-A` and `-D`; `-D warnings` applies last. Exit status 1 means that the code
  needs a change, 2 that the check could not be done.
- **Lints live in `locksley_syntax::lint`**, next to `check` but never in it: a `check` rule
  is a compile error, a lint has a level. The one lint on Rust items
  (`local_signal_deserialized`) is in the CLI, which parses the file with `syn`.
- **Canonical spellings are lints, `deny` by default**: `constant_splice`, `family_splice`,
  `id_list_of_one`, `spliced_id_reference`. They render what the literal form renders, so the
  macro accepts them. Only what has a literal form is reported: a constant of another module
  (`admin::id::X`) has none, since `#x` always means the `id` module in scope. A project that
  runs `locksley check` keeps one form without configuration.
- **Guesses prefer a miss to a false report.** `id_from_string`, `id_from_loop_index`,
  `url_from_string` and `class_alias` follow names only as far as the syntax shows what they
  are; a name bound by a pattern, and code inside another macro, count as unknown.
- **A suppression needs a reason**: `// locksley: allow(lint) reason`, before the element,
  attribute, statement, field or `ids!` entry that it is about. Without a reason it has no
  effect. It does not cover the children of an element, so that it cannot hide a new
  finding. Compile errors cannot be suppressed.
- **`--fix` changes only what is certain**: misplaced ids and classes, quoted names, literal
  ids, classes and id references whose names are checked ([0028](0028-migrate.md)), and the
  canonical spellings where the literal surely names the same constant. It never loses a
  comment, a token or a word glued to a string, never adds an error that `check` sees, formats the templates
  it changed, and goes on until no fix is left. The formatter itself still never reorders
  ([0010](0010-formatter-whitespace-only.md)).
- **`datastar` in `locksley.toml` repeats the cargo feature.** The CLI reads files, not the
  crate graph. Rejected: reading `Cargo.toml`, because any crate of a workspace can enable
  the feature.
- **Maud's templates are left alone**, by `check` and by `fmt`: a bare `html!` or
  `html_lazy!` that a `use` binds to Maud's is not Locksley's. Apps convert step by step.
  Where a `#[cfg(..)]` decides, the template is checked: a finding too many is seen, a missing one is not.
- `locksley fmt` reads `max_width` from the same file, so a broken file stops both commands.
- **The book's chapter "Lints" is generated from the registry** (#6): per lint the default level,
  whether `--fix` can fix it, a wrong and a right form. A test fails when the two differ, and
  `LOCKSLEY_BLESS=1` rewrites the list, so a new lint needs nothing by hand. `fixable` in the
  registry repeats what a lint's code does, because the list needs it without running the lint;
  `Finding::fix` asserts it in debug builds.
- **"Coming from Maud" marks a rule as enforced, lint or convention.** The test runs the lint on
  the row's own forms: it reports the wrong one, and no lint reports the right one. No lint
  reports the wrong form of a convention. Rejected: a second list of cases for the book.
- **Considered and not lints**: the number of signals on a page, long `js!` expressions, a class
  glued to a Datastar name with the feature `datastar`, unknown DOM events in `data-on`. The
  chapter gives the reasons.

## Consequences

- The book's tests see only their own branch: of two branches that touch lints and the book, the
  second has to be rebased and tested before it merges.
- Only a project that runs `locksley check` in CI gets the canonical spellings enforced.
- Nothing notices when `datastar` in `locksley.toml` and the cargo feature differ, except the
  findings.
- A name that `--fix` unquotes needs its constant; the CLI cannot see whether it exists.
- Fixing `id=(id::X) class=(class::C)` changes the order of the rendered attributes.
- `crate::id::X` is not reported, although it can be the module in scope: the syntax does not
  show it.
- Maud's macro is recognised only by a `use` that names `maud`, in the same module or block or
  one around it (a module around it counts through `use super::..`), also for a bare call inside a
  template ([0028](0028-migrate.md)). Otherwise (a re-export, `#[macro_use]`) its templates are reported, and
  `--fix` and `fmt` edit them.
