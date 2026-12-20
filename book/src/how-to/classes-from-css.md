# Generate the `class` module from CSS

Locksley reads no CSS. A template's `.cover` refers to `class::COVER`, and the app
provides that module. Generate it from the stylesheets in `build.rs`, so a class missing
from the CSS does not compile and a class no template uses is a `dead_code` warning.

The contract: a module named `class`, in scope where templates are written, with one
`pub(crate) const NAME: &str = "name";` per class. `NAME` is the class name in upper
case with `-` replaced by `_`.

## 1. Collect the class names

Collect the class selectors of your stylesheets with a CSS parser of your choice (for
example [lightningcss](https://crates.io/crates/lightningcss) or
[cssparser](https://crates.io/crates/cssparser)). Checked class names match
`[a-z][a-z0-9-]*`; reject other names in the build, or leave them to quoted classes
(`."md:flex"`), which are not checked.

## 2. Write the module

```rust
/// The constant's name for a class: upper case, `-` replaced by `_`.
fn const_name(class: &str) -> String {
    assert!(
        class.starts_with(|c: char| c.is_ascii_lowercase())
            && class.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
        "class .{class}: class names are lowercase kebab-case (a-z, 0-9, -)"
    );
    class.to_ascii_uppercase().replace('-', "_")
}

/// The body of the `class` module, one constant per class.
fn class_module(classes: &std::collections::BTreeSet<String>) -> String {
    classes
        .iter()
        .map(|class| format!("pub(crate) const {}: &str = {class:?};\n", const_name(class)))
        .collect()
}

let classes = ["book-list", "cover"].map(String::from).into();
assert_eq!(
    class_module(&classes),
    concat!(
        "pub(crate) const BOOK_LIST: &str = \"book-list\";\n",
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
