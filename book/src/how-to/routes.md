# Use routes from any router

Locksley needs two things from a web framework: a way to send the rendered page, and the
paths of its routes. For axum both come with the features `axum` and `datastar`
(see [Use templates in axum handlers](axum.md)). With any other framework or router, the app
writes them in a few lines.

## Implement `Route`

`js!`'s `@get`, `@post`, `@put`, `@patch`, `@query` and `@delete` take a `locksley::js::Route`
(feature `datastar`), and so do URL attributes like `href`, which accept nothing but
literals and routes under [`strict-values`](../reference/strict-values.md). A route is a
type whose `Display` writes the path, plus an empty `impl`:

```toml
[dependencies]
locksley = { git = "https://github.com/BalduinLandolt/locksley", rev = "<commit>", features = ["datastar"] }
percent-encoding = "2"
```

```rust
use std::fmt;

use locksley::{Html, html, js::Route};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};

/// What stays as it is in a path segment: ASCII letters, digits, `-` and `_`.
const SEGMENT: &AsciiSet = &NON_ALPHANUMERIC.remove(b'-').remove(b'_');

pub enum Shop<'a> {
    /// `/books/{id}/buy`
    Buy { id: u32 },
    /// `/tags/{name}`
    Tag { name: &'a str },
}

impl fmt::Display for Shop<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Shop::Buy { id } => write!(f, "/books/{id}/buy"),
            Shop::Tag { name } => write!(f, "/tags/{}", utf8_percent_encode(name, SEGMENT)),
        }
    }
}

impl Route for Shop<'_> {}

pub fn book_actions(id: u32, tag: &str) -> Html {
    html! {
        a href=(Shop::Tag { name: tag }) { (tag) }
        button data-on:click=js!{ @post(Shop::Buy { id }) } { "Buy" }
    }
}

assert_eq!(
    book_actions(7, "sci-fi/space opera").into_string(),
    concat!(
        r#"<a href="/tags/sci-fi%2Fspace%20opera">sci-fi/space opera</a>"#,
        r#"<button data-on:click="@post(&quot;/books/7/buy&quot;)">Buy</button>"#,
    ),
);
```

- **Percent-encode text in a path or a query.** Locksley escapes a route for HTML and for
  JavaScript, but it does not know where a segment ends: a `/`, `?` or `#` in a tag's name
  would change the route. The example uses the crate
  [`percent-encoding`](https://crates.io/crates/percent-encoding).
- **Never put `.`, `..` or an empty text in a segment.** A browser reads `%2E%2E` as `..`
  too, so a tag called `..` in `/tags/{name}/delete` would send the request to `/delete`. No
  encoding helps: refuse such names where they are created, or put an id in the path.
- **Keep the router's pattern next to the type**, as the comments above do, and test that
  each route reaches its handler: the compiler does not compare the two.

## Wrap the router's own URL type

Some frameworks build checked URLs themselves, as Rocket does with `uri!`. Rust does not
let an app implement `Route` for a type of another crate, so the app wraps it:

```rust
# /// Stands for the framework's type.
# pub struct Origin<'a>(std::borrow::Cow<'a, str>);
# impl std::fmt::Display for Origin<'_> {
#     fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
#         f.write_str(&self.0)
#     }
# }
use std::fmt;

/// A URL that the framework built, here Rocket's `rocket::http::uri::Origin`.
pub struct To(pub Origin<'static>);

impl fmt::Display for To {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl locksley::js::Route for To {}
# let url = To(Origin("/books/7/buy".into()));
# assert_eq!(locksley::js! { @post(url) }.to_string(), r#"@post("/books/7/buy")"#);
```

## Send the page

`Html::into_string` gives the document or fragment as a `String`. Send it as
`text/html; charset=utf-8`; most frameworks have a type that does:

| Framework | Response |
|---|---|
| actix-web | `web::Html::new(page)` |
| Rocket | `RawHtml(page.into_string())`, from `rocket::response::content` |
| another | the `String` as the body, with the header `Content-Type: text/html; charset=utf-8` |
