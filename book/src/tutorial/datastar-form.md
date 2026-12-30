# A Datastar form

[Datastar](https://data-star.dev/) adds behaviour to server-rendered HTML through
`data-*` attributes. With the feature `datastar`, Locksley checks each of those
attributes against Datastar 1.0.5 and types their values.

```toml
[dependencies]
locksley = { git = "https://github.com/BalduinLandolt/locksley", rev = "<commit>", features = ["datastar"] }
```

The page loads the Datastar bundle (`script type="module" src=".."`); see the
[Datastar guide](https://data-star.dev/guide/getting_started).

## Signals

Signals are Datastar's client state. Declare them with a struct that derives `Signals`;
each field is a typed signal. The derive generates a module named after the struct
(`SearchSignals` becomes `search_signals`) with one constant per field. Gather the
modules in one module called `signal`: `$query` in a template resolves against it, the
way `.name` resolves against `class`.

```rust
use locksley::Signals;

/// The search form's client state.
#[derive(Default, Signals)]
pub(crate) struct SearchSignals {
    pub query: String,
    pub _busy: bool,
}

/// Every signal module the views use, gathered once.
mod signal {
    pub(crate) use super::search_signals::*;
}
# fn main() {
#     assert_eq!(
#         SearchSignals::default().to_string(),
#         r#"{"query":"","_busy":false}"#,
#     );
# }
```

A signal whose name starts with `_` stays in the browser: Datastar does not send it with
requests.

## The form

```rust
# use std::fmt;
use locksley::{Html, Signals, html};

# mod id {
#     locksley::ids! { search, search-form }
# }
# #[derive(Default, Signals)]
# pub(crate) struct SearchSignals {
#     pub query: String,
#     pub _busy: bool,
# }
# mod signal {
#     pub(crate) use super::search_signals::*;
# }
/// The app's routes (any type that implements `locksley::js::Route`).
pub enum Route {
    Search,
}
# impl fmt::Display for Route {
#     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
#         f.write_str("/search")
#     }
# }
# impl locksley::js::Route for Route {}

pub fn search_form(state: &SearchSignals) -> Html {
    html! {
        form #search-form
            data-signals=(state)
            data-indicator=$_busy
            data-on:submit=js!{ @post(Route::Search) }
        {
            input #search type="search" data-bind=$query;
            button type="submit" data-attr:disabled=js!{ $_busy } { "Search" }
        }
    }
}
# fn main() {
#     assert_eq!(
#         search_form(&SearchSignals::default()).into_string(),
#         concat!(
#             r#"<form id="search-form" data-signals="{&quot;query&quot;:&quot;&quot;,&quot;_busy&quot;:false}" "#,
#             r#"data-indicator="_busy" data-on:submit="@post(&quot;/search&quot;)">"#,
#             r#"<input id="search" type="search" data-bind="query">"#,
#             r#"<button type="submit" data-attr:disabled="$_busy">Search</button></form>"#,
#         ),
#     );
# }
```

- `data-signals=(state)` renders the struct as the JSON object Datastar expects.
- `data-bind=$query` binds the input to the signal `query`. `data-indicator=$_busy` sets
  `_busy` while a request runs.
- `js!{ .. }` is a small checked expression language. `$_busy` is the signal,
  `@post(Route::Search)` Datastar's backend action with a
  [typed route](../how-to/routes.md). `js!` values have kinds (`Bool`, `Num`, `Str`,
  statements), and rustc checks that each attribute gets the kind it needs.
- Datastar's names keep Datastar's spelling, unquoted: `data-on:submit`,
  `data-attr:disabled`, `data-on:input__debounce.300ms`.

A misspelt attribute does not compile, and neither does a string where Datastar runs
code:

```rust,compile_fail
let markup = locksley::html! { button data-on-click="@post('/search')" { "Search" } };
```

The error says "unknown Datastar attribute `data-on-click`" and suggests
`data-on:click`. A string value would be the next error: Datastar values are typed.

Next: [Calling a JS function](js-function.md) adds a function that does not fit a small
expression.
