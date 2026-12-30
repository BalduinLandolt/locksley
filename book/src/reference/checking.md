# Checking

```text
locksley check [--config FILE] [--datastar | --no-datastar] [--format text|json]
               [--fix] [-W LINT] [-A LINT] [-D LINT] [-D warnings] [PATH...]
```

Reports what the macros reject and what the lints find in the `html!`, `html_lazy!`, `js!`
and `ids!` of the given files, or of the `.rs` files under the given directories (default
`.`). It does not compile anything, so it does not know types or whether a constant exists:
that is `cargo check`. [Lints](lints.md) lists the lints with their default levels, as does
`locksley check --help`.

```text
error[constant_splice]: write `.panel` instead of `.(class::PANEL)`
  --> src/views.rs:12:10
   = help: `.panel` is checked against the same constant when compiling; splices are for dynamic values
   = note: fixable with `locksley check --fix`
```

- `--format json` writes one object per line: `file`, `line`, `column`, `end_line`,
  `end_column`, `level`, `lint` (`null` for a compile error), `message`, `help` and, where
  there is one, `fix` (`start`, `end` in bytes, `replacement`).
- Exit status: 0 without errors, 1 with a compile error or a denied lint, 2 if the check
  could not be done (bad arguments or configuration, unreadable files, files that do not
  lex as Rust, with `--fix` also files that it cannot fix).
- In CI run `locksley check -D warnings`.

## Levels

A lint is at `allow` (not reported), `warn` or `deny` (an error). The nearest
`locksley.toml` from the current directory upwards sets them for a project, and `-A`, `-W`
and `-D` for one run; the last flag wins. `-D warnings` turns what is a warning after that
into an error.

```toml
# The app enables the feature `datastar`: check `data-*` names and `js!`.
datastar = true
# The line width of `locksley fmt`.
max_width = 100

[lints]
polling = "allow"
class_alias = "warn"
```

`datastar` has to match the cargo feature; `--datastar` and `--no-datastar` override it. An
unknown key, lint or level is an error, also for `locksley fmt`.

## Allowing a finding

A comment allows a lint in one place and says why:

```text
html! {
    // locksley: allow(quoted_checkable_name) defined by the map widget's stylesheet
    div."map" {}
}
```

- It stands before the element, attribute, splice, statement of `js!`, struct field or `ids!`
  entry that it is about, or behind other comments and attributes there. For a `js!` in Rust code
  it can also stand before the Rust statement.
- It covers an element's own ids, classes and attributes, not its children. For
  `script_style_splice` it stands in the `script`, before the splice. Before `@if`, `@for`,
  `@let` or a `match` arm it covers nothing inside; put it before what it is about.
- Without a reason it has no effect. Compile errors cannot be allowed.

## Fixing

`--fix` applies the fixes of what is reported, formats the templates that it changed and
reports the rest. It moves ids and classes before the attributes, removes unnecessary quotes
from names and writes literals instead of splices of constants.

- A name without quotes needs its constant (`class::PANEL`): compile to see a missing one.
- Attributes can render in another order (`class` before `id`).
- Files with CRLF line endings or a byte order mark are not fixed (exit status 2).

## Which macros

The macro path is empty, `locksley::` or `::locksley::`. A bare `html!` or `html_lazy!`
that a `use` binds to Maud's (`use maud::html`) is left alone, so an app can convert
step by step. The `use` has to name `maud`, stand in the same module or block or one
around it (a module around it counts through `use super::*`), have no `#[cfg(..)]`, and
be the only import of that name there. Where Maud's macro comes in another way (a
re-export, `#[macro_use]`), or inside a template of Locksley's, write `maud::html!`.
