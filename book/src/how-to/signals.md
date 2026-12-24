# Declare and use signals

Needs the feature `datastar`.

## Declare

A struct that derives `Signals` declares one typed signal per field:

```rust
use locksley::Signals;

/// The cart's client state.
#[derive(Default, Signals)]
pub(crate) struct CartSignals {
    pub quantity: i64,
    pub gift: bool,
    pub _open: bool,
    /// The cart's id; sent with every request, read only by the server.
    #[signals(server)]
    pub cart: i64,
}

/// Every signal module the views use, gathered once.
mod signal {
    pub(crate) use super::cart_signals::*;
}
# fn main() {
#     assert_eq!(
#         CartSignals::default().to_string(),
#         r#"{"quantity":0,"gift":false,"_open":false,"cart":0}"#,
#     );
# }
```

- The derive generates a module named after the struct in snake case
  (`CartSignals` -> `cart_signals`; `#[signals(module = name)]` picks another name)
  with one `Signal<K>` constant per field. Gather the modules in one module named
  `signal`: `$quantity` is `signal::quantity`.
- `Display` writes the struct as JSON, for `data-signals=(state)` and for SSE patches.
- Field types: `bool`, integers up to 32 bits, `i64`, `f64`, `String`, `&'static str`
  and `Cow<'static, str>`. `Option<String>` is not supported: use a `String`, empty for
  none. `#[serde(rename ..)]` and names with `__` are errors: the field name is the
  signal name.
- A name starting with `_` is local: Datastar does not send it with requests.
- Declare the struct at module level, not in a function body (the generated module
  imports its parent's items).

A signal no `js!` reads or writes is a `dead_code` warning when the struct is not `pub`.
Declare signal structs `pub(crate)`: the constants of a `pub` struct in a library are
public API and never warn. Mark a field that only the server reads with
`#[signals(server)]`.

Local signals are checked too, although rustc does not report unused names starting
with `_`: an unused `_open` is reported as "constant `local_signal_open` is never used"
at the field. `#[signals(server)]` on a local signal is an error, since Datastar never
sends it.

## Use

```rust
# use locksley::Signals;
use locksley::{Html, html};

# #[derive(Default, Signals)]
# pub(crate) struct CartSignals {
#     pub quantity: i64,
#     pub gift: bool,
#     pub _open: bool,
#     #[signals(server)]
#     pub cart: i64,
# }
# mod signal {
#     pub(crate) use super::cart_signals::*;
# }
pub fn cart(state: &CartSignals) -> Html {
    html! {
        div data-signals=(state) {
            input type="number" data-bind=$quantity;
            label { input type="checkbox" data-bind=$gift; "Gift wrap" }
            button data-on:click=js!{ $_open = !$_open } { "Details" }
            p style="display: none" data-show=js!{ $_open && $quantity > 1 } {
                "Several copies."
            }
        }
    }
}
# fn main() {
#     let html = cart(&CartSignals::default()).into_string();
#     assert!(html.contains(r#"<input type="number" data-bind="quantity">"#));
#     assert!(html.contains(r#"data-on:click="$_open = !$_open""#));
# }
```

- `data-bind`, `data-indicator` and `data-ref` take `$name`. A misspelt name is rustc's
  "cannot find value `quantty` in module `signal`".
- In `js!`, `$name` reads or assigns the signal; rustc checks its kind
  (`$quantity == "3"` does not compile: "cannot compare `Num` with").

## Patch signals from the server

A struct of the signals a response sets derives `Signals` with `#[signals(patch)]`. It
declares nothing; each field is checked against `signal::<field>`, which must exist and
have the field's kind:

```rust
# use locksley::Signals;
# #[derive(Default, Signals)]
# pub(crate) struct CartSignals {
#     pub quantity: i64,
#     pub _open: bool,
# }
# mod signal {
#     pub(crate) use super::cart_signals::*;
# }
/// What the answer to "add to cart" sets.
#[derive(Signals)]
#[signals(patch)]
pub(crate) struct Added {
    pub quantity: i64,
}
# fn main() {
#     assert_eq!(Added { quantity: 2 }.to_string(), r#"{"quantity":2}"#);
# }
```

Its `Display` is the JSON for Datastar's `datastar-patch-signals` event.
