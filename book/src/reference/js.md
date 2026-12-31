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
| `@get(route, ..)` `@post` `@put` `@patch` `@query` `@delete` | Datastar's backend actions with a typed route and [options](#backend-actions) |
| `@name(args)` | the app's JS function, the stub `action::name` |
| `name`, `book.id.0`, `(expr)` | a Rust value, JSON-encoded |
| `include = [$name]`, `exclude = "pattern"` | a [filter](#filters), only as the whole value of the attributes that take one |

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
| `Num` | numbers, integers up to 32 bits, `i64`, `f64` (`f64::INFINITY` renders `Infinity`), `Num` signals |
| `Str` | strings, `str`, `String`, `Cow<str>`, `Id`, `Str` signals |
| `Stmts` | assignments, `if`, `;`, actions, `el.focus()` |
| `Any` | `null`, the result of an app JS function without a declared type |
| `Data` | `json(..)`, only for the option [`payload`](#payload) |
| `Filter` | a [filter](#filters), only for `data-json-signals` and `data-on-signal-patch-filter` |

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
- `null` has the kind `Any`, so it is accepted wherever a value is, except in the options of a
  backend action that take a `Bool` or a number, and in `headers`.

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

`@get`, `@post`, `@put`, `@patch`, `@query` and `@delete` take a `locksley::js::Route`, a type
whose `Display` gives the path (with the feature `axum`, every axum-extra
`TypedPath`), or `&R` or `&&R` of a route `R` (dereference another pointer:
`@post(*r)`). The route renders as a JSON string.
[Use routes from any router](../how-to/routes.md) shows how to write one.

Options follow the route, in any order: `@post(route, form, retry = never)`. Those that are
Datastar's have its names. An action sends one thing, `signals`, `form` or `payload`:

| Option | Meaning |
|---|---|
| `signals = all` | send every signal (Datastar's default) except the local ones, `$_name` |
| `signals = none` | send no signals |
| `signals = [$q, $_page]` | send [these signals](#a-list-of-signals), also local ones |
| `form` | send the fields of the form around the element, and no signals |
| `form = #id` | send the fields of the form with that id: `#edit`, `#edit-(id)`, `# "x"` or `#(expr)` |
| `payload = { q: $q }` | send [this value](#payload) in place of the signals |

The others say how it is sent:

| Option | Meaning |
|---|---|
| `headers = { "X-Name": value }` | add [headers](#headers) |
| `retry = auto` | repeat the request after a network error (Datastar's default) |
| `retry = error` | repeat it after a network error and after a 4xx or 5xx answer |
| `retry = always` | repeat it after a network error and after every answer but 204, 3xx and a 200 with HTML, JSON or JavaScript |
| `retry = never` | never repeat it: for a write that must not run twice |
| `retryInterval = 1000` | the wait before the first repeat, in milliseconds (default 1000) |
| `retryScaler = 2` | what each wait is multiplied by to give the next (default 2) |
| `retryMaxWait = 30_000` | the longest wait, in milliseconds (default 30 000) |
| `retryMaxCount = 10` | how many repeats before Datastar gives up (default 10); `f64::INFINITY` for no limit |
| `requestCancellation = auto` | abort a running request with the same action and URL (Datastar's default) |
| `requestCancellation = cleanup` | also abort it when the element goes away, or when its attribute sends another request with the same action |
| `requestCancellation = disabled` | abort nothing |
| `openWhenHidden = true` | go on in a hidden tab (default: `false` for `@get`, `true` for the others) |

- `@get` states what it sends, because it ends up in the query string and so in access
  logs. `@delete` uses the query string too. The other actions, `@query` too, send a body.
- `@query` sends the HTTP method QUERY: a read, like `@get`, with its data in the body.
  axum 0.8 has no route function for it: [register it with `any`](#query-with-axum).
- `always` is for a long-lived event stream, which it opens again when it ends. Datastar
  reads a 200 of any other or no content type as an event stream, so it also repeats an
  action whose handler answers with an empty 200 (`()` or `StatusCode::OK` in axum). Answer
  with 204 to end it.
- Datastar stops after 10 repeats, and a stream that ended normally counts: a long-lived
  one with `retry = always` needs a higher `retryMaxCount`. A `retry:` line in the event
  stream replaces `retryInterval`.
- The retry options are errors with `retry = never`, which would ignore them.
- Without `openWhenHidden`, hiding the tab aborts the request, and showing it sends the
  request again, whatever `retry` says. With `openWhenHidden = false` that also happens to
  a write that has already run on the server.
- `requestCancellation` compares the action and the URL of the route: two requests that
  differ only in what they send count as the same one.

### `@query` with axum

axum 0.8 has no `routing::query`, and its `MethodFilter` has no `QUERY`. `axum::routing::any`
takes the request, but it matches every HTTP method: the handler also answers GET, POST,
DELETE and the others on that path, except those that have a handler of their own there
(`any(search).get(page)`). If that matters, check the method in the handler:

```rust
use axum::http::{Method, StatusCode, header};
use axum::response::IntoResponse;
use axum::{Router, routing::any};
use locksley::html;

async fn search(method: Method) -> impl IntoResponse {
    if method != Method::QUERY {
        return (StatusCode::METHOD_NOT_ALLOWED, [(header::ALLOW, "QUERY")]).into_response();
    }
    html! { p { "Results" } }.into_response()
}

pub fn app() -> Router {
    Router::new().route("/search", any(search))
}
```

`Allow` names what the path answers, so add the methods that have a handler of their own.

### A list of signals

`signals = [$q, $page]` sends these signals and no others. An element of the list is `$name`
or `$(expr)` with a `Signal` value.

- A local signal in the list is sent: naming it is the wish to send it. `signals = all`
  leaves local signals out.
- A signal that holds an object is sent whole, except the names in it that start with `_`.
- There is no form for "all but these": it would also send every signal added later.

### Payload

`payload` sends a value in place of the signals: an object, any `js!` value, or a Rust value
as `locksley::json(&value)`.

```rust
# use locksley::{Signals, html, js::Route};
use locksley::json;

#[derive(serde::Serialize)]
struct Filter {
    tags: Vec<String>,
    page: u32,
}
# #[derive(Default, Signals)]
# pub(crate) struct PageSignals { pub q: String }
# mod signal { pub(crate) use super::page_signals::*; }
# struct Search;
# impl std::fmt::Display for Search {
#     fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("/search") }
# }
# impl Route for Search {}

# fn main() {
let filter = Filter { tags: vec!["sf".to_owned()], page: 2 };
let markup = html! {
    button data-on:click=js!{ @post(Search, signals = [$q]) } { "Search" }
    button data-on:click=js!{ @post(Search, payload = { q: $q, filter: json(&filter) }) } {
        "Search science fiction"
    }
};
assert_eq!(
    markup.into_string(),
    concat!(
        r#"<button data-on:click="@post(&quot;/search&quot;, "#,
        r#"{filterSignals: {include: /^(q)(\.|$)/}})">Search</button>"#,
        r#"<button data-on:click="@post(&quot;/search&quot;, {payload: {&quot;q&quot;: $q, "#,
        r#"&quot;filter&quot;: {&quot;tags&quot;:[&quot;sf&quot;],&quot;page&quot;:2}}})">"#,
        r#"Search science fiction</button>"#,
    ),
);
# }
```

**A list or a payload?** `signals = [$q]` and `payload = { q: $q }` send the same body, but
not at the same time:

| | `signals = [..]` | `payload = ..` |
|---|---|---|
| is read | again for each repeat | once, when the action runs |
| a repeat sends | what the signals are then | what they were at the click |
| can hold | signals under their own names | other names, other values, Rust data |

Use a list when the server should get the current state, such as the text of a search field.
Use a payload when it should get what the user saw when clicking, or something that is not a
signal.

- An object's names are identifiers or strings (`{ title: $title, "a b": 1 }`), and its
  values `js!` values or objects. There is no shorthand (`{ $title }`) and no array: write
  `json(&[1, 2])`.
- `$x ? json(&a) : json(&b)` and `$x ? json(&a) : null` are payloads too, with `json(..)`
  before `null`.
- An app function that returns nothing sends `null`. (Datastar takes `undefined` for no payload
  and would send every signal, so `js!` writes `?? null` after a value that may be
  `undefined`.)
- As in any JSON pasted into JavaScript, `json` loses the precision of integers above 2^53, and
  a key `__proto__`.

### Headers

`headers = { "X-CSRF-Token": token }` adds headers to Datastar's own. A value is a `Str`, a `Num`
or a `Bool`, sent as text, and like a payload it is read once, when the action runs.

- Errors: the headers that Datastar sets (`Accept`, `Content-Type`, `Datastar-Request`,
  `Last-Event-ID`), and those that a browser drops without a word (`Cookie`, `Host`,
  `User-Agent`, `Sec-*` and the other
  [forbidden names](https://fetch.spec.whatwg.org/#forbidden-request-header)).
- Not checked: the characters of a value. With one above U+00FF (`ł`, an emoji) or a line break
  the browser refuses the request; Datastar repeats it as after a network error and gives up.
  Send such text in the body.

In `data-effect`, a signal in a payload or in `headers` makes the effect run again when it
changes. The signals that `signals` sends do not.

### A form with several submit buttons

Each button carries its own action, so the routes stay typed and no `formaction` is read:

```rust
# use locksley::{html, js::Route};
#
# struct SaveDraft;
# impl std::fmt::Display for SaveDraft {
#     fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("/draft") }
# }
# impl Route for SaveDraft {}
# struct Publish;
# impl std::fmt::Display for Publish {
#     fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("/publish") }
# }
# impl Route for Publish {}
let markup = html! {
    form {
        input name="title" aria-label="Title" required;
        button data-on:click=js!{ @post(SaveDraft, form) } { "Save draft" }
        button data-on:click=js!{ @post(Publish, form, retry = never) } { "Publish" }
    }
};
# assert_eq!(
#     markup.into_string(),
#     concat!(
#         r#"<form><input name="title" aria-label="Title" required>"#,
#         r#"<button data-on:click="@post(&quot;/draft&quot;, {contentType: &quot;form&quot;})">Save draft</button>"#,
#         r#"<button data-on:click="@post(&quot;/publish&quot;, {contentType: &quot;form&quot;, retry: &quot;never&quot;})">Publish</button></form>"#,
#     ),
# );
```

- Datastar validates the form first, unless it has `novalidate`: an invalid form shows the
  browser's messages and is not sent. In 1.0.5 a `data-indicator` signal of the button
  then stays true, also after a later request that succeeds.
- The clicked button's `name` and `value` are sent with the fields. The body is
  URL-encoded, or multipart if the form has `enctype="multipart/form-data"`.
- While it sends the form, Datastar keeps the browser from submitting it as well. That
  covers a click that runs the action at once, on the button's own form. Write
  `data-on:click__prevent` for any other: the action is in an `if`, the handler has
  `__debounce`, `__delay`, `__throttle` or `__viewtransition`, `form = #id` names another
  form, or the button has `formnovalidate`. With `__once` write `type="button"`: after the
  first click no handler is left to prevent anything.
- A button outside the form needs `form = #id`; its HTML attribute `form` does not count.

## Filters

`data-json-signals` shows the signals as JSON, and `data-on-signal-patch` runs when signals
change. A filter says which ones: `include = ..`, `exclude = ..` or both, separated by `,`.
Each is a list of signals or a regular expression.

```rust
# use locksley::{Signals, html};
# #[derive(Default, Signals)]
# pub(crate) struct PageSignals { pub query: String, pub page: i64, pub saved: bool }
# mod signal { pub(crate) use super::page_signals::*; }
# fn main() {
let markup = html! {
    pre data-json-signals=js!{ include = [$query, $page] } {}
    pre data-json-signals=js!{ exclude = r"^user\.password$" } {}
    div data-on-signal-patch=js!{ $saved = false }
        data-on-signal-patch-filter=js!{ include = [$query] } {}
};
# assert_eq!(
#     markup.into_string(),
#     concat!(
#         r#"<pre data-json-signals="{&quot;include&quot;: &quot;^(query|page)(\\.|$)&quot;}"></pre>"#,
#         r#"<pre data-json-signals="{&quot;exclude&quot;: &quot;^user\\.password$&quot;}"></pre>"#,
#         r#"<div data-on-signal-patch="$saved = false" "#,
#         r#"data-on-signal-patch-filter="{&quot;include&quot;: &quot;^(query)(\\.|$)&quot;}"></div>"#,
#     ),
# );
# }
```

- Without `include` a filter starts from every signal, also the local ones (`$_name`); without
  `exclude` it leaves out none.
- An element of a list is `$name` or `$(expr)` with a `Signal` value. It stands for the signal and
  everything inside it, also names that start with `_`.
- A filter can be built in Rust and spliced: `let f = js!{ include = [$query] };`, then
  `data-json-signals=(f)`.
- `include = []` and `exclude = ""` let nothing through; the lint
  [`empty_signal_filter`](lints.md#empty_signal_filter) warns about them.

A regular expression is JavaScript's, written as a string, or a Rust value that is one
(`PATTERN`, `(format!(..))`). It is for what a list cannot name, such as a value inside a signal.

- It is tested against the path of each value, `user.name`, and matches anywhere in it:
  `"q"` also matches `subq`. Write `"^q$"` for one name.
- It has no slashes around it and no flags: `"/^q$/"` and `"/^q$/i"` are errors. For `i` write
  `[Qq]`. So is every literal of that shape, with a `/` at the start and another one that only
  letters or nothing follow, such as `"/api/v"`. If the slashes are meant as text, write a
  Rust string in parentheses, `("/api/v")`. Any other `/` is text: `"src/"`, `"/abc"`.
- The pattern itself is not checked. A malformed one is an error in the browser's console: at
  once for `data-json-signals`, at each change for `data-on-signal-patch-filter`.
- Text from data can hold characters that are special in a pattern. It never runs as code, but
  it can match more than its own name.

For `data-on-signal-patch-filter`:

- It belongs on the element with the `data-on-signal-patch`. Alone it does nothing, and
  the lint [`signal_patch_filter_alone`](lints.md#signal_patch_filter_alone) warns.
- Datastar reads it once, when it applies `data-on-signal-patch`. A morph that changes only the
  filter has no effect.
- A change of one element of an array has the path `items.0`, so `"^items$"` misses it and
  `[$items]` does not. (For `data-json-signals` an array is one value, `items`.)
- A computed signal never gets through, because its changes send no patch: name the signals it is
  computed from.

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
