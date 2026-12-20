# Calling a JS function

`js!` has no arithmetic, loops or browser APIs. What does not fit a small expression is a
JavaScript function in a file, registered as a Datastar action and called from `js!` as
`@name(..)`. `locksley-build` reads the JS files in the app's build script and writes a
Rust stub per function, so rustc checks every call: the name, the number of arguments
and their kinds.

This chapter adds a keyboard shortcut: `/` focuses the search field.

## The function

Each `*.js` file in the action directory is an ES module whose exports are actions. The
first parameter is Datastar's context (`_` when unused); the others are the arguments,
typed with JSDoc:

```js
// static/js/actions/page.js

/**
 * Focuses the element with this id, if it is on the page.
 *
 * @param {string} id
 */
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
[Check JS actions in `build.rs`](../how-to/js-actions.md) for the details.

## Generate the stubs

Add the build dependency and a build script:

```toml
[build-dependencies]
locksley-build = { git = "https://github.com/BalduinLandolt/locksley", rev = "<commit>" }
```

```rust,ignore
// build.rs
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out_dir = std::path::PathBuf::from(std::env::var("OUT_DIR")?);
    locksley_build::actions("static/js/actions")
        .entry("static/js/app.js")
        .write(out_dir.join("actions.rs"))?;
    Ok(())
}
```

Include the stubs in a module named `action`, where `js!` looks for them:

```rust,ignore
/// The stubs, as an app includes them: `js!` resolves `@name(..)` to `action::name`.
mod action {
    include!(concat!(env!("OUT_DIR"), "/actions.rs"));
}
```

## Call it

```rust
use locksley::{Html, html};

# mod id {
#     locksley::ids! { search }
# }
# #[allow(non_snake_case)]
# mod action {
#     use locksley::js::{Arg, Call, Stmts, Str};
#     pub fn focusId(id: impl Arg<Str>) -> Call<Stmts> {
#         Call::new("focusId", [id.into_arg()])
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
An exported function no `js!` calls is a `dead_code` warning.

That completes the tutorial. The [how-to guides](../how-to/classes-from-css.md) cover
each part in more depth; the [reference](../reference/syntax.md) has every rule.
