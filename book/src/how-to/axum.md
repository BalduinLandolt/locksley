# Use templates in axum handlers

A complete small app, with a cart that Datastar updates, is in the repository:
[`examples/axum`](https://github.com/BalduinLandolt/locksley/tree/main/examples/axum).

## Return `Html` from a handler

With the feature `axum`, `Html` implements `IntoResponse` (`text/html; charset=utf-8`),
so a handler returns the template directly:

```toml
[dependencies]
locksley = { git = "https://github.com/BalduinLandolt/locksley", rev = "<commit>", features = ["axum"] }
axum = "0.8"
```

```rust
use axum::{Router, routing::get};
use locksley::{Html, html};

async fn index() -> Html {
    html! { h1 { "Bookshop" } }
}

pub fn app() -> Router {
    Router::new().route("/", get(index))
}
```

Write one function per page and per region the server sends again, and give the
region's root element a declared id, so a Datastar patch finds it.

## Typed routes in `js!`

`@get`, `@post`, `@put`, `@patch`, `@query` and `@delete` take a route: a type that implements
`locksley::js::Route` (`Display` gives the path), or `&R` or `&&R` of such a type `R`.
[Use routes from any router](routes.md) shows how to write one by hand.
With the features `axum` and `datastar`, every axum-extra `TypedPath` is a `Route`, so the
router and the templates share one type:

```toml
[dependencies]
locksley = { git = "https://github.com/BalduinLandolt/locksley", rev = "<commit>", features = ["axum", "datastar"] }
axum = "0.8"
axum-extra = { version = "0.12", features = ["typed-routing"] }
serde = { version = "1", features = ["derive"] }
```

```rust
use axum::Router;
use axum_extra::routing::{RouterExt, TypedPath};
use locksley::{Html, html};
use serde::Deserialize;

#[derive(TypedPath, Deserialize)]
#[typed_path("/books/{id}/buy")]
pub struct Buy {
    pub id: u32,
}

pub fn buy_button(book: u32) -> Html {
    html! {
        button data-on:click=js!{ @post(Buy { id: book }) } { "Buy" }
    }
}

async fn buy(Buy { id }: Buy) -> Html {
    html! { p { "Book " (id) " is in the cart." } }
}

pub fn app() -> Router {
    Router::new().typed_post(buy)
}
# assert_eq!(
#     buy_button(7).into_string(),
#     r#"<button data-on:click="@post(&quot;/books/7/buy&quot;)">Buy</button>"#,
# );
```

`@get` states what it sends: `@get(route, signals = none)`, `@get(route, signals = [$q])`,
`@get(route, signals = all)`, `@get(route, form)` or a `payload`. The other actions send all signals unless told otherwise,
Datastar's default. `@post(route, form)` sends a form's fields, for a handler that takes
axum's `Form`; see [Backend actions](../reference/js.md#backend-actions) for the options
and for a form with several submit buttons.

## Answer a Datastar request

A handler that a Datastar action calls can return `Html` like any other. Datastar puts each
top-level element of the answer in the place of the element with the same id. It reads the
answer only if the status is 200, so a form with an error in it is sent with 200 too.

A request that fails changes nothing on the page, so tell the visitor. Datastar sends the event
`datastar-fetch` at each step of a request; the example app handles it with a small JS function
(`requestProblem` in `app.js`), and shows how the same forms work without JavaScript.

To change signals as well, or to send several updates over time, answer with an event stream
(`text/event-stream`). Use the
[Datastar Rust SDK](https://crates.io/crates/datastar) for the framing, and give it the
rendered template (`Html::into_string`) for a `datastar-patch-elements` event. A struct
that derives `Signals` with `#[signals(patch)]` renders the JSON for a
`datastar-patch-signals` event (see [Declare and use signals](signals.md)).
