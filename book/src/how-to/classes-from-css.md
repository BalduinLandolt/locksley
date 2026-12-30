# Generate the `class` module from CSS

Locksley reads no CSS. A template's `.cover` refers to `class::COVER`, and the app
provides that module. Generate it from the stylesheets in `build.rs`, so a class missing
from the CSS does not compile and a class no template uses is a `dead_code` warning.

The contract: a module named `class`, in scope where templates are written, with one
`pub(crate) const NAME: &str = "name";` per class. `NAME` is the class name in upper
case with `-` replaced by `_` and `_` replaced by a middle dot, `·` (U+00B7):

| Class | Constant |
|---|---|
| `card-title` | `CARD_TITLE` |
| `card--active` | `CARD__ACTIVE` |
| `card_title` | `CARD·TITLE` |
| `card__title` | `CARD··TITLE` |
| `card__title--active` | `CARD··TITLE__ACTIVE` |

The dot keeps names apart that differ only in `-` and `_`, as they do in the BEM style.
Templates write the class as in the CSS, `.card__title`, and never the dot.

## 1. Collect the class names

Collect the class selectors of your stylesheets with a CSS parser of your choice (for
example [lightningcss](https://crates.io/crates/lightningcss) or
[cssparser](https://crates.io/crates/cssparser)). Checked class names match
`[a-z][a-z0-9_-]*`; reject other names in the build, or leave them to quoted classes
(`."md:flex"`), which are not checked.

## 2. Write the module

```rust
/// The constant's name for a class: upper case, `_` replaced by `·`, then `-` by `_`.
fn const_name(class: &str) -> String {
    assert!(
        class.starts_with(|c: char| c.is_ascii_lowercase())
            && class.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "-_".contains(c)),
        "class .{class}: class names use a-z, 0-9, - and _ and start with a letter"
    );
    class.to_ascii_uppercase().replace('_', "·").replace('-', "_")
}

/// The body of the `class` module, one constant per class.
fn class_module(classes: &std::collections::BTreeSet<String>) -> String {
    classes
        .iter()
        .map(|class| format!("pub(crate) const {}: &str = {class:?};\n", const_name(class)))
        .collect()
}

let classes = ["book-list", "card__title", "cover"].map(String::from).into();
assert_eq!(
    class_module(&classes),
    concat!(
        "pub(crate) const BOOK_LIST: &str = \"book-list\";\n",
        "pub(crate) const CARD··TITLE: &str = \"card__title\";\n",
        "pub(crate) const COVER: &str = \"cover\";\n",
    ),
);
```

In `build.rs`, write the result to `OUT_DIR` and tell Cargo to rerun when a stylesheet
changes:

```rust,no_run
# fn class_module(_: &std::collections::BTreeSet<String>) -> String { String::new() }
# fn collect_classes(_: &str) -> std::collections::BTreeSet<String> { Default::default() }
// build.rs
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out_dir = std::path::PathBuf::from(std::env::var("OUT_DIR")?);
    println!("cargo::rerun-if-changed=static/css");
    let classes = collect_classes("static/css");
    std::fs::write(out_dir.join("classes.rs"), class_module(&classes))?;
    Ok(())
}
```

## 3. Include it

Include the file in the crate root as
`mod class { include!(concat!(env!("OUT_DIR"), "/classes.rs")); }`. Templates in other
modules bring it into scope with `use crate::class;`.

## Name a class in Rust code

Most code never names a constant. For a class that depends on a condition, toggle the
literals: `.card__title--active[active]`, or `.open[open].closed[!open]` for one of two.

A constant is needed where a class is a value, such as an argument of a function that
renders `.(class)`:

```rust
# mod class {
#     pub(crate) const CARD··TITLE: &str = "card__title";
# }
# use locksley::{Html, html};
fn heading(class: &str, text: &str) -> Html {
    html! { h2.(class) { (text) } }
}

let markup = heading(class::CARD··TITLE, "Dune");
# assert_eq!(markup.into_string(), r#"<h2 class="card__title">Dune</h2>"#);
```

To get the dot, type `class::CARD` and let rust-analyzer complete the name, or copy it from
the generated file. Do not write `_` for it: `class::CARD__TITLE` is the class
`card--title`, and compiles if there is one.

rustc and Clippy accept the dot by default, with one exception. If two names with `_` differ
only in `0` and `o` or in `1` and `i` (`step__0` and `step__o`), rustc warns that the constants
look alike (`confusable_idents`). Rename one, or write `#![allow(confusable_idents)]` in the
crate root; on the module it has no effect.

Two of their lints that are off by default
reject it, `non_ascii_idents` and `clippy::disallowed_script_idents`, and an `allow` on the module
does not help. An app that turns one of them on quotes the names with `_`
(`."card__title"`, `# "main_nav"`, unchecked) and leaves them out of the module and of `ids!`.
`locksley check --fix` would remove the quotes, so the app also allows that lint, which then
reports no quoted name any more:

```toml
# locksley.toml
[lints]
quoted_checkable_name = "allow"
```
