# Crates and features

## Crates

| Package | Holds |
|---|---|
| `locksley` | the runtime: `Html`, `ToHtml`, `Id`, `IdRef`, `IdRefList`, `Trusted`, `json`, escaping, axum, Datastar value traits, `js` (`Js<K>`, kinds, signals); re-exports the macros |
| `locksley-macros` | `html!`, `html_lazy!`, `ids!`, `id!`, `js!`, `js_stubs!`, `derive(Signals)`: proc macros and code generation |
| `locksley-syntax` | the parser with recovery, AST, diagnostics, lossless printer, `check`, the Datastar table, the `js!` grammar |
| `locksley-fmt` | the formatter library |
| `locksley-cli` | the `locksley` binary: [`fmt`](formatting.md), [`check`](checking.md), [`list`](checking.md#listing-names) and [`migrate`](checking.md#converting-mauds-templates) |

An app depends on `locksley` only. Dependencies point one way: `locksley-cli` uses
`locksley-fmt`, `locksley-fmt` and `locksley-macros` use `locksley-syntax`, and
`locksley` uses only `locksley-macros`.

## Features of `locksley`

| Feature | Effect |
|---|---|
| `axum` | `Html` implements `IntoResponse` (`text/html; charset=utf-8`); with `datastar`, every `TypedPath` of axum-extra 0.12 is a `locksley::js::Route`. Depends on axum and axum-extra |
| `json` | `json(&value)`: data in a [`script`](syntax.md#script-and-style) |
| `datastar` | implies `json`; Datastar 1.0.5 attributes: checked names and typed values (`locksley::datastar`, with the version in `VERSION`), `js!`, `js_stubs!` and `derive(Signals)` (`locksley::js`) |
| `maud` | a bridge to Maud 0.28 (below) |
| `strict-values` | value checks that need types, for applications only ([The `strict-values` feature](strict-values.md)) |

None is on by default. Cargo unifies features: a feature that any crate in a build
enables is on for every crate in that build. That is why `strict-values` is for
applications only, and why `datastar` checks every `data-*` name in the build once one
crate enables it.

## Minimum supported Rust version

Every crate declares its minimum supported Rust version (MSRV) as `rust-version`, which
crates.io shows; for a git dependency it is in the repository's `Cargo.toml`. Cargo
refuses to build a crate with an older compiler and names the version it needs.

- It is the lowest version on which all crates compile with all features. CI compiles them
  on it.
- It rises only when a dependency or a needed language feature requires it. There is no
  promise to support a number of past Rust releases.
- A raise is not a breaking change; it can come with any release, and the changelog names
  it.

## The `maud` bridge

With the feature `maud`, `locksley::ToHtml` is implemented for `maud::Html`,
`maud::ToHtml` for `locksley::Html` and `HtmlLazy`, and `From` converts between the two
`Html` types. An app moving from Maud view by view splices either side with `(x)`. Ids and
classes are checked only on the Locksley side, so convert whole views rather than single
elements ([Move an app from Maud](../how-to/move-from-maud.md)).

In a Locksley template, a value in an element body or in `srcdoc` renders through the first of
these that its type has: Locksley's `ToHtml`, Maud's `ToHtml`, `Display`. So a type with an
`impl maud::ToHtml` renders the same markup in a converted view. In generic code the bounds
decide: a `T: Display` renders its text.

```rust
# use std::fmt;
struct Badge(&'static str);

impl maud::ToHtml for Badge {
    fn append_html_to(&self, output: &mut maud::Output) {
        output.push(maud::html! { b { (self.0) } });
    }
}

impl fmt::Display for Badge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

let markup = locksley::html! { p title=(Badge("new")) { (Badge("new")) } };
assert_eq!(markup.into_string(), r#"<p title="new"><b>new</b></p>"#);
```

- Other attributes take `Display` only, whatever else the type has
  ([Attribute values](syntax.md#attribute-values)). Maud renders its `ToHtml` there, so such a
  value can change when you convert the view.
- Directly in `script` and `style`, only `maud::Html` of Maud's types is taken
  ([`script` and `style`](syntax.md#script-and-style)).
- Without the feature, `Badge` renders its `Display` text in the body too. Cargo unifies
  features, so the feature decides this for every crate in the build. For the text, write
  `(badge.to_string())`.
- In a Maud template, Maud's macro decides: a type with Locksley's `ToHtml` and `Display`, but
  without Maud's `ToHtml`, renders its `Display` text there. Give it Maud's `ToHtml` too, or
  write `(locksley::html! { (x) })`.
- Where both traits are in scope, `x.to_html()` is ambiguous on a type that has both, such as
  `Html`, `HtmlLazy` or `String`. Write `locksley::ToHtml::to_html(&x)`.
