# Lints

A lint reports code that compiles and is probably a mistake, or that has a simpler form.
[`locksley check`](checking.md) runs the lints, `cargo build` does not. "Checking" says how to
[set a lint's level](checking.md#levels), [allow one finding](checking.md#allowing-a-finding)
and [fix findings](checking.md#fixing).

The examples with `js!` or `data-*` attributes assume the feature `datastar` (`datastar = true`
in `locksley.toml`). Only [`spaced_dot_in_name`](lints.md#spaced_dot_in_name) is for templates
without it.

## The lints

[`--fix`](checking.md#fixing) can fix findings of a *fixable* lint, but not every one; the output
marks those that it can fix.

<!-- lints:begin (LOCKSLEY_BLESS=1 cargo nextest run -p locksley-book-tests lint_reference) -->

### `class_alias`

`allow` by default: a class or id splice of a local that is only another name for a constant.

```text
// wrong
@let kind = class::OPEN; p.(kind) {}

// right
p.open {}
```

### `client_routing`

`warn` by default: a link to `#` with a click handler.

```text
// wrong
a href="#" data-on:click=js!{ $open = true } { "Open" }

// right
button data-on:click=js!{ $open = true } { "Open" }
```

### `constant_id_new`

`warn` by default: `Id::new("..")` in a template: a fixed id that is not declared.

```text
// wrong
p #(Id::new("intro")) {}

// right
p #intro {}
```

### `constant_in_class_splice`

`warn` by default: a class or id splice that only chooses between constants.

```text
// wrong
p.(if open { class::OPEN } else { class::CLOSED }) {}

// right
p.open[open].closed[!open] {}
```

### `constant_splice`

`deny` by default, fixable: a splice of a class or id constant, instead of the literal.

```text
// wrong
p.(class::OPEN) {}

// right
p.open {}
```

### `data_show_without_hidden`

`allow` by default: `data-show` on an element without a `style`, which flashes before Datastar runs.

```text
// wrong
p data-show=js!{ $open } {}

// right
p style="display: none" data-show=js!{ $open } {}
```

### `empty_signal_filter`

`warn` by default: a signal filter that lets nothing through: `include = []` or `exclude = ""`.

```text
// wrong
pre data-json-signals=js!{ include = [] } {}

// right
pre data-json-signals=js!{ include = [$query] } {}
```

### `family_splice`

`deny` by default, fixable: a splice of an id family's function or of `id!`, instead of the literal.

```text
// wrong
p #(id::book__(id)) {}

// right
p #book-(id) {}
```

### `id_family_overlap`

`warn` by default: two families of one `ids!` that can render the same id.

```text
// wrong
ids! { row-(&'static str), row-(i64)-(i64) }

// right
ids! { row-(i64), cell-(i64)-(i64) }
```

### `id_from_loop_index`

`warn` by default: an element id built from the index of a loop, which moves when the list changes.

```text
// wrong
@for (i, book) in books.iter().enumerate() { li #book-(i) { (book.title) } }

// right
@for book in &books { li #book-(book.id) { (book.title) } }
```

### `id_from_string`

`warn` by default: a string as an id, instead of an `Id` or a family.

```text
// wrong
li #(format!("book-{}", book.id)) {}

// right
li #book-(book.id) {}
```

### `id_list_of_one`

`deny` by default, fixable: a list with one id, instead of the id.

```text
// wrong
p aria-labelledby=(#title) {}

// right
p aria-labelledby=#title {}
```

### `inline_handler`

`warn` by default: an event handler attribute with inline JavaScript.

```text
// wrong
button onclick="history.back()" {}

// right
button data-on:click=js!{ @back() } {}
```

### `local_signal_deserialized`

`warn` by default: a local signal (`_name`) that `Deserialize` expects, although the server never gets it.

```text
// wrong
#[derive(Signals, Deserialize)] struct Search { query: String, _open: bool }

// right
#[derive(Signals, Deserialize)] struct Search { query: String, #[serde(skip_deserializing)] _open: bool }
```

### `polling`

`warn` by default: `data-on-interval` that calls `@get` or `@query`.

```text
// wrong
div data-on-interval__duration.60s=js!{ @get(Stock, signals = none) } {}

// right
div data-init=js!{ @get(StockStream, signals = none) } {}
```

### `quoted_checkable_name`

`warn` by default, fixable: a quoted class or id that could be checked.

```text
// wrong
div."panel" {}

// right
div.panel {}
```

### `quoted_datastar_name`

`warn` by default, fixable: a quoted Datastar attribute that could be checked.

```text
// wrong
button "data-on:click"=js!{ $open = true } {}

// right
button data-on:click=js!{ $open = true } {}
```

### `quoted_id_with_space`

`warn` by default: a quoted id with a space, which is two ids.

```text
// wrong
p aria-labelledby=# "title hint" {}

// right
p aria-labelledby=(#title #hint) {}
```

### `script_style_splice`

`warn` by default: content of `script` or `style` that compiles and is probably a mistake.

```text
// wrong
script { "let x = \"" (json(name)) "\";" }

// right
script { "let x = " (json(name)) ";" }
```

### `signal_patch_filter_alone`

`warn` by default: `data-on-signal-patch-filter` on an element without `data-on-signal-patch`.

```text
// wrong
div data-on-signal-patch-filter=js!{ include = [$query] } {}

// right
div data-on-signal-patch=js!{ $page = 1 } data-on-signal-patch-filter=js!{ include = [$query] } {}
```

### `spaced_dot_in_name`

`warn` by default: a space before a `.` that is part of a `data-` name (without the feature `datastar`).

```text
// wrong
div data-ignore__self .card {}

// right
div.card data-ignore__self {}
```

### `spliced_id_reference`

`deny` by default, fixable: `attr=#(id)` for one spliced id, instead of `attr=(id)`.

```text
// wrong
label for=#(id) {}

// right
label for=(id) {}
```

### `suppression_without_reason`

`warn` by default: a suppression comment without a reason, which has no effect.

```text
// wrong
fn f() {
    // locksley: allow(polling)
    g();
}

// right
fn f() {
    // locksley: allow(polling) the supplier has no stream
    g();
}
```

### `unknown_element_or_attribute`

`allow` by default: an element or attribute that HTML, SVG and ARIA do not have (`--strict-html` denies it).

```text
// wrong
p { input placehodler="Title"; }

// right
p { input placeholder="Title"; }
```

### `unknown_lint`

`warn` by default: a suppression comment that names no lint.

```text
// wrong
fn f() {
    // locksley: allow(poling) the supplier has no stream
    g();
}

// right
fn f() {
    // locksley: allow(polling) the supplier has no stream
    g();
}
```

### `url_from_string`

`warn` by default: a URL built from strings, instead of a typed route.

```text
// wrong
a href=(format!("/books/{}", book.id)) {}

// right
a href=(BookPage { id: book.id }) {}
```

<!-- lints:end -->

## Not lints

Some checks were considered and left out:

- **The number of signals on a page:** which signals a page renders is known only to the
  compiler, and any limit is arbitrary. The compiler warns about an unused signal of a
  struct that is not `pub`.
- **Long `js!` expressions:** `js!` has no arithmetic or loops and cannot define
  functions, so they stay short.
- **A `.class` that became part of a Datastar name:** finding it needs the app's list of
  classes. [`spaced_dot_in_name`](lints.md#spaced_dot_in_name) reports the usual spelling
  without the feature `datastar`.
- **A `data-on` key that is no DOM event:** an app can dispatch events of its own.
