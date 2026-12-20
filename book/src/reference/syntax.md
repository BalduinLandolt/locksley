# Template syntax

The template syntax is [Maud 0.28's](https://maud.lambda.xyz/), with the differences
listed on this page and in [Classes, ids and id references](classes-and-ids.md) and
[Datastar attributes](datastar.md).

## Macros and runtime API

| Item | What it is |
|---|---|
| `html! { .. }` | a template, evaluated to `Html` (a `const` when it has no splices) |
| `html_lazy! { .. }` | a template rendered when it is spliced or written, as `HtmlLazy` |
| `Html` | rendered HTML: `into_string`, `from_already_escaped`, `from_already_escaped_const` |
| `ToHtml` | what a splice `(x)` takes; implemented for strings, numbers, `Html`, ... |
| `Output`, `display`, `DOCTYPE` | Maud's names and meaning |
| `ids!`, `id!`, `Id`, `IdRef`, `IdRefList` | ids ([Classes, ids and id references](classes-and-ids.md)) |
| `js!`, `derive(Signals)`, `locksley::datastar`, `locksley::js` | feature `datastar` |

Moving from Maud is a path change (`maud::` to `locksley::`) plus the rules in
[Coming from Maud](coming-from-maud.md). The deprecated `Markup` alias is not there.

## Elements

```rust
# use locksley::html;
# mod id {
#     locksley::ids! { shelf, shelf-title }
# }
# mod class {
#     pub(crate) const PANEL: &str = "panel";
#     pub(crate) const WIDE: &str = "wide";
#     pub(crate) const FIELD: &str = "field";
# }
# let wide = true;
let markup = html! {
    section #shelf.panel.wide[wide] aria-labelledby=#shelf-title {
        h2 #shelf-title { "New books" }
        input.field type="search" name="q";
        br;
    }
};
# assert_eq!(
#     markup.into_string(),
#     concat!(
#         r#"<section class="panel wide" id="shelf" aria-labelledby="shelf-title">"#,
#         r#"<h2 id="shelf-title">New books</h2>"#,
#         r#"<input class="field" type="search" name="q"><br></section>"#,
#     ),
# );
```

The order is fixed: the tag, then the `#id` and `.class`es, then named attributes, then
a body `{ .. }` or `;` for a void element (`br;`, not `br /`). An `#id` or `.class`
after the first named attribute is an error that shows the reordered element (Maud
allows any order). The rendered order is the classes, the id, then the named
attributes. A nameless element (`.x { .. }`, `#y { .. }`) is a `div`.

## Attributes

- `name="text"`, `name=(expr)` (escaped), `name=[option]` (omitted for `None`),
  `name` alone (an empty attribute), `name[cond]` (an empty attribute when `cond` holds).
- `.class[cond]` is a toggled class.
- Names may contain `-` and `:` (`aria-label`, `xml:lang`). A quoted name
  (`"data-theme"=(theme)`) is written as is and is not checked.
- In a name that starts with a bare `data-`, once a `:` or a `__` has appeared, a `.`
  continues the name (`data-on:input__debounce.300ms`, `data-bind:form.title`). In other
  names a `.` ends the name: `xml:lang .x` is an attribute and a misplaced class.
- `id` and `class` take only `(expr)` or `[option]`; write `#x` and `.x.y` for
  literals ([Classes, ids and id references](classes-and-ids.md)). Attribute names
  compare ASCII-case-insensitively for these rules (`ID`, `Class`).

## Splices and text

Text is a string literal. `(expr)` splices any `ToHtml` value, escaped; a spliced `Html`
is not escaped again. `@let x = ..;` binds a value inside a block.

## Control flow

```rust
# use locksley::html;
# mod id {
#     locksley::ids! { books, book-(u32) }
# }
# mod class {
#     pub(crate) const SOLD_OUT: &str = "sold-out";
# }
# pub struct Book { pub id: u32, pub title: &'static str, pub sold_out: bool }
# pub enum Filter { All, InStock }
# let books = [Book { id: 7, title: "Dune", sold_out: true }];
# let filter = Filter::All;
let markup = html! {
    @if books.is_empty() {
        p { "No books." }
    } @else {
        ul #books {
            @for book in &books {
                li #book-(book.id).sold-out[book.sold_out] { (book.title) }
            }
        }
    }
    @match filter {
        Filter::All => a href="/books?filter=in-stock" { "In stock only" },
        Filter::InStock => a href="/books" { "All books" },
    }
};
# assert_eq!(
#     markup.into_string(),
#     concat!(
#         r#"<ul id="books"><li class="sold-out" id="book-7">Dune</li></ul>"#,
#         r#"<a href="/books?filter=in-stock">In stock only</a>"#,
#     ),
# );
```

Keywords take `@`: `@if`, `@else`, `@if let`, `@for`, `@while`, `@match`, `@let`.
`@let` lives inside a block.

## Other differences from Maud

- Toggled classes never produce a stray space: `p.a[on].x` renders `class="x a"` (Maud
  renders `class=" xa"`), and `p.a[off].b[on]` renders `class="b"`.
- After a syntax error the parser recovers and reports later errors too, and the macro
  still expands everything that parsed, so splices around a typo are still
  type-checked.
- Diagnostics are plain `compile_error!`s, the same on stable and nightly; help texts
  are extra `help: ...` lines in the message.
- A duplicate `#id` is reported but does not stop the expansion.
- A hard error skips the whole failed markup (an element, or a control flow construct up
  to its `;` or body). When the error sits in a splice or another non-brace group, the
  skip runs on to the next `;` or brace group and can take the following markup with
  it; skipped markup is neither type-checked nor checked for its own errors. A skipped
  `@let` can cause follow-up "cannot find value" errors, and variables whose only uses
  were skipped can cause unused-variable warnings.
- Not ported from Maud: the framework integrations other than axum (actix-web, rocket,
  warp, poem, salvo, submillisecond), the `json` feature (Rust values reach JavaScript
  through `js!`, JSON-encoded) and the deprecated `Markup` alias.
