# Checking

```text
locksley check [--config FILE] [--datastar | --no-datastar] [--format text|json]
               [--strict-html] [--fix] [-W LINT] [-A LINT] [-D LINT] [-D warnings]
               [PATH...]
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
# Unknown elements and attributes are errors.
strict_html = true

[lints]
polling = "allow"
class_alias = "warn"
```

`datastar` has to match the cargo feature; `--datastar` and `--no-datastar` override it. An
unknown key, lint or level is an error, also for `locksley fmt`.

## Unknown elements and attributes

`strict_html = true`, or `--strict-html` for one run, reports names that HTML and SVG do not
have, and attributes that the element does not take:

```text
error[unknown_element_or_attribute]: `label` has no attribute `fro`
```

- It is the lint `unknown_element_or_attribute`: the key sets it to `deny`, and `[lints]` can
  lower it. The flag counts as `-D unknown_element_or_attribute` in its place among the flags.
- Known are the names of the HTML Standard, SVG 2 and WAI-ARIA 1.2, obsolete ones included.
  The case of letters does not matter.
- Not checked: the attributes of custom elements (`my-icon`), everything in `math`, names in
  quotes, and `data-*`, which the Datastar rules check.
- In an `svg` the names are those of SVG. The root of a template can stand in an `svg` or not,
  so names of both are accepted there. A template whose root is a part of a `math` is reported
  and needs a comment that allows it.
- For an attribute that only a browser defines (`webkitdirectory`), write the name in quotes.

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
from names and writes literals instead of splices of constants and of strings (`id="cart"`,
`class="card lead"`, `for="search"`).

- It never writes a name that nothing checks (`."md:flex"`): that name can be a typo.
- A name without quotes needs its constant (`class::PANEL`): compile to see a missing one.
- Attributes can render in another order (`class` before `id`).
- Files with CRLF line endings or a byte order mark are not fixed (exit status 2).

## Which macros

The macro path is empty, `locksley::` or `::locksley::`. A bare `html!` or `html_lazy!`
that a `use` binds to Maud's (`use maud::html`) is left alone, so an app can convert
step by step. The `use` has to name `maud`, stand in the same module or block or one
around it (a module around it counts through `use super::*`), have no `#[cfg(..)]`, and
be the only import of that name there. Where Maud's macro comes in another way (a
re-export, `#[macro_use]`), write `maud::html!`. The same holds for a bare `html!` inside a
template: a `use` around it decides, and without one it is Locksley's.

## Converting Maud's templates

```text
locksley migrate [--write] [--config FILE] [--datastar | --no-datastar] PATH[:LINE]...
```

Converts templates of Maud 0.28, each written `locksley::html!` with the templates nested in it,
and changes nothing else in the file. [Move an app from Maud](../how-to/move-from-maud.md) shows
the way through an app.

- `PATH:LINE` takes the templates that start in this line. `PATH` takes every one that is visibly
  Maud's in a file or directory, and lists those that it cannot tell.
- The templates go to stdout and the report to stderr. With `--write` they replace the old ones.
- It applies the fixes of `check --fix`, and those that `check` leaves out because they write names
  that nothing checks: quoted names, and `class={ .. }` as `.{ .. }`.
- It reports the errors and lints that are left, and what [renders
  differently](coming-from-maud.md#same-code-other-html). A template with errors is written too.
- Not converted, with the reason: a template in a `macro_rules!`, one without braces
  (`html!(..)`), one under another name (`use maud::html as markup`), and one that does not parse.
- Exit status: 0 without errors, 1 if an error is left or a template was not converted, 2 if it
  could not be done.

## Listing names

```text
locksley list [classes] [ids] [signals] [datastar] [--format text|json]
              [--config FILE] [--datastar | --no-datastar] [PATH...]
```

Lists the names in the templates, `js!` and `ids!` of the files: literal classes, ids and id
families, signals with their kinds, and Datastar attributes. Without a kind it lists all;
signals and Datastar attributes need `datastar`, as in `locksley check`.

```text
class     book-list            3 uses  src/views.rs:40:17
id        book-(i64)           1 use   declared src/ids.rs:14:5
signal    $_open: Bool, local  1 use   declared src/signals.rs:9:5
datastar  data-on:click        2 uses  src/views.rs:41:9
```

The place is that of the first declaration, or of the first use if there is none.

- A name with 0 uses can be in use. Uses in Rust code (`id::X`, `id!{ .. }`), in
  `macro_rules!`, in strings and in the values of `class=..` and `id=..`, for example, are not
  counted.
- `--format json` writes one object per name and line: `kind`, `name`, `declared` (for ids and
  signals) and `uses`, both with every place (`file`, `line`, `column`), and `uses_complete`,
  which is false because of the uses that are not counted. A signal's declaration also has
  `struct`, `type`, `signal_kind`, `server` and `local`; a Datastar attribute has `plugin`,
  `key` and `modifiers`.
- A signal's kind is `unknown` where its type is an alias or another path that `list` cannot
  read.
- Exit status: 0, or 2 if names can be missing (bad arguments or configuration, files that
  cannot be read or parsed, syntax errors in a template). What could be read is still listed.
