# js! reference

`js!{ .. }` (feature `datastar`) is a small checked expression language for Datastar
values. It is deliberately not JavaScript: anything larger goes into a JS function
([Declare JS actions with `js_stubs!`](../how-to/js-actions.md)). It is written as an
attribute value (`data-show=js!{ $open }`, parsed by `html!` itself) or standalone in
Rust code, where it is a `locksley::js::Js<K>`.

## Grammar

| Form | Meaning |
|---|---|
| `$name` | the signal `signal::name` ([Declare and use signals](../how-to/signals.md)) |
| `#name`, `#book-(id)` | the id `id::NAME` (or a family member) as a string; `#(expr)` an id value |
| `"text"`, `12`, `1.5`, `true`, `false`, `null` | literals |
| `==` `!=` | comparison, rendered `===` `!==` |
| `<` `>` `<=` `>=` | comparison of numbers |
| `&&` `\|\|` `!` | logic on `Bool` |
| `c ? a : b` | a value by condition |
| `$name = value` | assignment to a signal |
| `if c { .. } else if c { .. } else { .. }` | statements by condition |
| `a; b` | a sequence of statements |
| `evt.key`, `el.focus()`, `$title.trim()` | members from the tables below |
| `@get(route)` `@post` `@put` `@patch` `@delete` | Datastar's backend actions with a typed route |
| `@name(args)` | the app's JS function, the stub `action::name` |
| `name`, `book.id.0`, `(expr)` | a Rust value, JSON-encoded |

Anything else (arithmetic, `===`, regular expressions, `new`, template literals,
JavaScript globals such as `document`, `Math` or `window`, unknown members) is an error
that points to a JS function. Template literals do not even lex as Rust (`` ` `` is
rustc's error, not `js!`'s).

## Kinds

Every value has a kind, and rustc checks what the expression does through generic
functions with readable `on_unimplemented` messages:

| Kind | Values |
|---|---|
| `Bool` | comparisons, `&&` `\|\|` `!`, `true`, `bool`, `Bool` signals |
| `Num` | numbers, integers up to 32 bits, `i64`, `f64`, `Num` signals |
| `Str` | strings, `str`, `String`, `Cow<str>`, `Id`, `Str` signals |
| `Stmts` | assignments, `if`, `;`, actions, `el.focus()` |
| `Any` | `null`, the result of an app JS function without a declared type |

- `==` and `!=` take two values of the same kind (`Any` matches every kind); `<` `>`
  `<=` `>=` take numbers; `&&` `||` `!` and conditions take `Bool` (no truthiness); the
  branches of `? :` have one kind; an assignment takes the signal's kind.
- A single value is a value of its kind; anything else (`if`, `;`, assignments) is
  statements. A value is not a statement: `js!{ if $open { "x" } }` and
  `data-on:click=js!{ $pop == "x" }` are errors. Statements are assignments, `if`,
  actions and the methods of `evt` and `el`.
- A Rust value in statement position must be a statement (`Js<Stmts>`): a `String`
  there does not compile, so text never becomes code. A `Js<Str>` built elsewhere and
  spliced into a statement attribute as `(v)` renders as a JSON string, which does
  nothing.
- `null` has the kind `Any`, so it is accepted wherever a value is.

## Members

| Receiver | Members |
|---|---|
| `evt` | `key`, `pointerType` (`Str`); `clientX`, `clientY` (`Num`); `ctrlKey`, `metaKey`, `shiftKey`, `altKey`, `repeat`, `isComposing` (`Bool`); `preventDefault()`, `stopPropagation()` (statements) |
| `el` | `focus()`, `blur()`, `remove()` (statements) |
| a `Str` value | `trim()` (`Str`), `startsWith(v)`, `endsWith(v)`, `includes(v)` (`Bool`), `length` (`Num`) |

A handler that submits on Enter checks `evt.repeat`, which is true for the repeated
events of a held key, and `evt.isComposing`, which is true while an input method (IME)
is composing text and Enter only confirms it:

```rust
# use locksley::{Signals, html, js::Route};
#
# #[derive(Default, Signals)]
# pub(crate) struct PageSignals { pub title: String }
# mod signal { pub(crate) use super::page_signals::*; }
# struct Add;
# impl std::fmt::Display for Add {
#     fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("/books") }
# }
# impl Route for Add {}
# fn main() {
let markup = html! {
    input data-bind=$title data-on:keydown=js!{
        if evt.key == "Enter" && !evt.repeat && !evt.isComposing { @post(Add) }
    };
};
# assert_eq!(
#     markup.into_string(),
#     concat!(
#         r#"<input data-bind="title" data-on:keydown="if (evt.key === &quot;Enter&quot; "#,
#         r#"&amp;&amp; !evt.repeat &amp;&amp; !evt.isComposing) { @post(&quot;/books&quot;) }">"#,
#     ),
# );
# }
```

## Rust values

An identifier starts a Rust value (`trigger`, `book.id.0`), never a JavaScript variable,
so JavaScript's globals are reserved. A chain's members are Rust's too: `name.trim()`
trims in Rust before the text becomes JSON, while `(name).trim()` is the JavaScript
member on the JSON value. `(` `)` are always Rust, never JavaScript grouping: build a
part with its own `js!` and splice it, and the printer adds parentheses where the
operators need them.

Spliced Rust values are data: they are JSON-encoded, with `;` written as `\u003b`
(Datastar splits value expressions at `;`, and its string matching there trips over a
string ending in a backslash). Text built in Rust with `format!` stays a
JSON string.

```rust
use locksley::{Signals, html, js, js::Js};

# #[derive(Default, Signals)]
# pub(crate) struct PageSignals { pub pop: String, pub count: i64 }
# mod signal { pub(crate) use super::page_signals::*; }
/// A value built once and spliced where it is needed.
pub fn toggle(name: &str) -> Js<js::Stmts> {
    js! { $pop = $pop == name ? "" : name }
}

# fn main() {
let markup = html! {
    button data-on:click=(toggle("cart")) { "Cart" }
    p data-show=js!{ $count > 0 && $pop == "cart" } { "Some" }
};
assert_eq!(
    markup.into_string(),
    concat!(
        r#"<button data-on:click="$pop = $pop === &quot;cart&quot; ? &quot;&quot; : &quot;cart&quot;">Cart</button>"#,
        r#"<p data-show="$count &gt; 0 &amp;&amp; $pop === &quot;cart&quot;">Some</p>"#,
    ),
);
# }
```

A `Js` value carries its precedence, so a value built by one `js!` and spliced into
another is parenthesised only where the operator needs it.

## Backend actions

`@get`, `@post`, `@put`, `@patch` and `@delete` take a `locksley::js::Route`, a type
whose `Display` gives the path (with the feature `typed-routing`, every axum-extra
`TypedPath`), or `&R` or `&&R` of a route `R` (dereference another pointer:
`@post(*r)`). The route renders as a JSON string. `@get` states which signals it sends:
`@get(route, signals = none)` or `@get(route, signals = all)`; the others send all
signals, Datastar's default.

## App functions

`@name(args)` calls `action::name`, a stub per JS function that returns a
`locksley::js::Call` and checks the arity and the argument kinds. `js_stubs!` declares
the stubs and checks each against its JS file. A stub written by hand works the same way,
unchecked:

```rust
#[allow(non_snake_case)]
mod action {
    use locksley::js::{Arg, Call, Num, Str};

    /// The left edge of the menu, kept in the viewport.
    pub fn menuLeft(x: impl Arg<Num>) -> Call<Str> {
        Call::new("menuLeft", [x.into_arg()])
    }
}
# use locksley::Signals;
# #[derive(Default, Signals)]
# pub(crate) struct PageSignals { pub menu_x: i64 }
# mod signal { pub(crate) use super::page_signals::*; }
# fn main() {
#     let markup = locksley::html! { div data-style:left=js!{ @menuLeft($menu_x) } {} };
#     assert_eq!(markup.into_string(), r#"<div data-style:left="@menuLeft($menu_x)"></div>"#);
# }
```

## No text becomes a `Js`

There is no way to make a `Js` from a runtime string, and its `Debug` is redacted. The
functions `js!` expands to take typed values (literals go through the JSON of `ToJs`,
each member has its own function, actions are enums), and the traits that hand text to a `Js` (`AsSignal`,
`SignalType`) are sealed. `Js` text therefore comes only from `js!`'s grammar, JSON of
Rust values, checked signal names, routes (JSON) and `Call` stubs (checked
identifiers).
