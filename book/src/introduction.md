# Introduction

Locksley is an HTML template library for Rust: an `html!` macro in the spirit of
[Maud](https://maud.lambda.xyz/), with checks Maud cannot give.

- Literal classes and ids are checked constants: `.cover` is `class::COVER`, `#cart` is
  `id::CART`. A misspelt name does not compile.
- Id-reference attributes (`for`, `aria-describedby`, ...) take ids, not strings.
- With the feature `datastar`, every `data-*` attribute is checked against
  [Datastar](https://data-star.dev/) 1.0.5, and its value is a typed `js!` expression.
- The app's JavaScript functions are called through stubs declared with `js_stubs!`,
  each checked against its JS file.

```rust
use locksley::{Html, html};

# mod class {
#     pub(crate) const PRICE: &str = "price";
# }
fn price_tag(title: &str, price: &str) -> Html {
    html! {
        p { (title) ": " span.price { (price) } }
    }
}

assert_eq!(
    price_tag("Dune", "12.00").into_string(),
    r#"<p>Dune: <span class="price">12.00</span></p>"#,
);
```

The syntax stays close to Maud on purpose, and the runtime API keeps Maud's names
(`html!`, `Html`, `ToHtml`).

## Status

Pre-release (0.0.x). The syntax and API may change before 0.1.

## How this book is organised

- **Tutorial**: one path from a first page to a Datastar form that calls a JS function.
  Start here.
- **How-to guides**: one task each (generate the `class` module, declare ids, use
  signals, check JS actions, serve templates from axum, use routes from any router).
- **Reference**: every rule, dry and complete. [Coming from Maud](reference/coming-from-maud.md)
  lists the habits from Maud and HTML that Locksley rejects, with the error each gives.
- **Explanation**: why Locksley exists and how it fits Datastar's way of building pages.

The API documentation is on [docs.rs](https://docs.rs/locksley). Every Rust example in
this book is compiled as a doctest.
