# Calling a JS function

`js!` has no arithmetic, loops or browser APIs. What does not fit a small expression is a
JavaScript function in a file, registered as a Datastar action and called from `js!` as
`@name(..)`. `js_stubs!` declares a Rust stub per function and checks it against the JS
file at compile time, so rustc checks every call: the name, the number of arguments and
their kinds.

This chapter adds a keyboard shortcut: `/` focuses the search field.

## The function

Each file in the action directory is an ES module whose exports are actions. The first
parameter is Datastar's context (`_` when unused); the others are the arguments:

```js
// static/js/actions/page.js

// Focuses the element with this id, if it is on the page.
export function focusId(_, id) {
  document.getElementById(id)?.focus();
}
```

## Register it with Datastar

The page loads one entry module instead of the Datastar bundle. It imports Datastar and
registers every export of every action file:

```js
// static/js/app.js
import { action } from "datastar";
import * as page from "./actions/page.js";

for (const module of [page]) {
  for (const [name, apply] of Object.entries(module)) action({ name, apply });
}
```

`"datastar"` resolves through an import map on the page; see
[Declare JS actions with `js_stubs!`](../how-to/js-actions.md) for the details.

## Declare the stub

Declare the function in a module named `action`, where `js!` looks for it, with the path
of its file (relative to the Rust file, here `src/main.rs`, like `include_str!`) and the
kind of its argument:

```rust
mod action {
    locksley::js_stubs! {
        "../static/js/actions/page.js":
        fn focusId(id: Str);
    }
}
```

The macro checks the line against the file: the file must have an
`export function focusId(..)` that takes one argument after the context, or the build
fails at `focusId`. Without `->` the function returns statements; `-> Num`, `-> Str`,
`-> Bool` and `-> Any` declare a value.

## Call it

```rust
use locksley::{Html, html};

# mod id {
#     locksley::ids! { search }
# }
# mod action {
#     locksley::js_stubs! {
#         "../static/js/actions/page.js":
#         fn focusId(id: Str);
#     }
# }
pub fn shortcuts() -> Html {
    html! {
        div data-on:keydown__window=js!{
            if evt.key == "/" {
                evt.preventDefault();
                @focusId(#search)
            }
        } {}
    }
}
# assert_eq!(
#     shortcuts().into_string(),
#     concat!(
#         r#"<div data-on:keydown__window="if (evt.key === &quot;/&quot;) "#,
#         r#"{ evt.preventDefault(); @focusId(&quot;search&quot;) }"></div>"#,
#     ),
# );
```

`#search` in `js!` is the id `id::SEARCH` as a string. A misspelt function name is
"cannot find function `focusID` in module `action`", a missing argument is rustc's
"this function takes 1 argument but 0 arguments were supplied", and a string where a
function takes a number is "js!: this argument is a `locksley::js::Str`, the function
takes a `Num`".
A stub no `js!` calls is a `dead_code` warning.

That completes the tutorial. The [how-to guides](../how-to/classes-from-css.md) cover
each part in more depth; the [reference](../reference/syntax.md) has every rule.
