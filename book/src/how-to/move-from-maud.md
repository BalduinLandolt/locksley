# Move an app from Maud

Templates move one at a time, and Maud's and Locksley's can stand in one file. The steps are the
same by hand and with `locksley migrate`, which converts a template and reports what is left.

## 1. Set up

- Bring the app to Maud 0.28 first. From 0.27, `Render` is now `ToHtml`, and `PreEscaped(x)` is
  `Html::from_already_escaped(x)`.
- Add `locksley` with the feature `maud`, next to `maud`
  ([The `maud` bridge](../reference/crates-and-features.md#the-maud-bridge)). Either kind of
  template then splices the other's markup. Without the feature, a type that has Maud's `ToHtml`
  and `Display` renders its `Display` text, without an error.
- Provide the modules [`class`](classes-from-css.md) and [`id`](ids-and-families.md). Each module
  with converted templates imports them: `use crate::{class, id};`.
- An app with Datastar can start without the feature `datastar` and turn it on later. Give
  `migrate` the flag `--datastar` (or `datastar = true` in `locksley.toml`) from the start: it
  quotes the `data-*` names that are not Datastar's, which nothing does later, and lists the
  strings with JavaScript that become `js!`. They still compile until you turn the feature on.
- Install the tool: `cargo install locksley-cli`, or before the release of 0.1
  `cargo install --locked --git https://github.com/BalduinLandolt/locksley locksley-cli`.

## 2. Convert a template

```text
locksley migrate src/books.rs:12          # prints the template of line 12
locksley migrate --write src/books.rs:12  # replaces it in the file
locksley migrate --write src/books.rs     # every template that is visibly Maud's
```

```rust
# mod class { pub const CARD: &str = "card"; pub const FIELD_LABEL: &str = "field-label"; }
# mod id { locksley::ids! { new-book, new-title } }
use maud::{Html, html};

fn before(name: &str) -> Html {
    html! {
        div id="new-book" class="card" {
            label for="new-title" class="field-label" { (name) }
        }
    }
}

fn after(name: &str) -> Html {
    locksley::html! {
        div #new-book.card { label.field-label for=#new-title { (name) } }
    }
    .into()
}
# assert!(before("Title").into_string().contains(r#"for="new-title""#));
# assert!(after("Title").into_string().contains(r#"for="new-title""#));
```

The tool does not write the `.into()`: rustc asks for it where a function returns Maud's `Html`.
In a splice, leave it out. Or let the function return `locksley::Html`.

What the tool reports, and what to do about it:

- **Errors** are what the macro rejects and the tool cannot repair, such as a string with
  JavaScript in a `data-*` attribute (with `--datastar`). Each has a help text;
  [Coming from Maud](../reference/coming-from-maud.md) lists the rules.
- **"renders differently"**: the template compiles, but its HTML is not the same.
  [Same code, other HTML](../reference/coming-from-maud.md#same-code-other-html) has the repairs.
- **Quoted names** (`."md:flex"`) are those that the naming rule does not cover. Nothing checks
  them, and nothing checks names in a block (`.{ "card " (kind) }`), which is not in the list.
- **"not converted"**: the reason is given. A template whose `html!` is not visibly Maud's (it
  comes from a prelude) is converted when you name its line.

The compiler finds the rest: a missing import of `class` or `id` ("cannot find module or crate
`id`"), missing constants in them, and a string where an id or code is wanted. Write
`Id::new(&text)` for an id built from data and `Trusted(css)` for CSS that you vouch for.

`locksley fmt` and `locksley check` leave alone what is visibly Maud's. They take a bare `html!`
from a prelude for Locksley's, and `check --fix` can then write what Maud rejects, so convert such
files before you run it on them. `migrate` formats only what it converts. A template of
Locksley's around a converted one, or after it on its line, can still change with the next
`locksley fmt`.

## 3. Finish a file

When rustc reports Maud's `html` as an unused import, no template that it compiles is written with
the bare `html!` any more:

1. Delete the import of `maud` and run `cargo check --all-targets` with the app's features.
   Besides the errors that you expect in this file, one at a `html!`, in another file or in a macro
   shows who else uses the import.
2. Import the same names from Locksley: `use maud::{Html, html};` becomes
   `use locksley::{Html, html};`. For Maud's old name write `use locksley::{Html as Markup, html};`.
3. Shorten `locksley::html!` to `html!` and remove the `.into()`s.

In this order the compiler sees every use. A template of Maud's that is still there would
otherwise become one of Locksley's without an error.

## 4. Remove Maud

First turn each `impl maud::ToHtml` into an `impl locksley::ToHtml`, and only then remove the
feature `maud` and the dependency. If the feature goes first, a type that also has
`Display` renders its text instead of its markup, and nothing reports it.

The same happens to types of other crates that have Maud's `ToHtml` and `Display`. Before you
remove the feature, look for such values in your templates:

- Components of a crate that uses Maud: keep the feature as long as you use them.
- `serde_json::Value` with Maud's feature `json`: in an element body its JSON becomes ordinary
  text, with `&lt;` for `<` where Maud writes `\u003c`. In a `script` it does not compile, with or
  without the feature: write `(json(&value))` there (locksley's feature `json`).
