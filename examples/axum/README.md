# A bookshop with Locksley, axum and Datastar

A list of books, a page per book, a cart that is updated in place and an order form.

```sh
cargo run -p locksley-example-axum
```

Then open <http://127.0.0.1:3000>. The browser loads Datastar from a CDN and checks its hash.

## What to look at

| In | You see |
|---|---|
| `src/main.rs` | routes as types (axum-extra's `TypedPath`), handlers that return `Html` |
| `src/views.rs` | the modules `class`, `id`, `signal` and `action`, which the names in the templates are checked against; forms with `@post`; one function for the region that the answers replace |
| `src/app.js` | the functions that `js!` calls, declared with `js_stubs!` |
| `src/tests.rs` | tests that call the router without a socket |
| `locksley.toml` | the settings of `locksley check` and `locksley fmt` |

Misspell something in `src/views.rs` (`.shelv`, `for=#quantty`, `$_bsy`) and run
`cargo check`. In this directory, `cargo run -p locksley-cli -- check` runs the lints.

## What the app takes care of

Each of these is a few lines, marked by a comment:

- **A request fails or takes long:** a message says so (`requestProblem` in `app.js`, and
  `data-on:datastar-fetch__debounce.5s` in `views.rs`).
- **A double click:** while a request runs, no form sends another one. The buttons are
  `aria-disabled` and keep the keyboard focus. After a quick answer, "Remove" ignores the second
  click, which would hit the next book (`isSecondClick`).
- **An order arrives twice** all the same, because the browser repeats it: it finds an empty cart
  (`order` in `main.rs`).
- **The focused button goes away with the answer:** the focus moves to the cart (`keepFocus`).
- **The visitor goes back:** the page shows the cart as it is, not as it was (`finish` in
  `main.rs`, `region` in `views.rs`).
- **No JavaScript, or Datastar does not load:** links and forms work as in any page (`answer` in
  `main.rs`).
- **An address leads nowhere:** the visitor gets a page of the shop (`finish` in `main.rs`).

## What it leaves out

A database, and accounts: all visitors share one cart, in memory. An app with a session per
visitor also protects its forms against requests from other sites.

In an app of your own, depend on Locksley by version or git revision instead of `path`, and see
the how-tos on [axum](https://balduinlandolt.github.io/locksley/how-to/axum.html) and on
[generating the `class` module](https://balduinlandolt.github.io/locksley/how-to/classes-from-css.html).
