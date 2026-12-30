# Declare JS actions with `js_stubs!`

What does not fit a `js!` expression is a JS function in the app's action directory (for
example `static/js/actions/`), registered as a Datastar action and called from `js!` as
`@name(args)`. `js_stubs!` declares a Rust stub per function and checks it against the
JS file at compile time, so rustc checks every call.

## 1. Write the action files

Each file of the directory is an ES module whose exports are actions:

```js
// static/js/actions/menu.js
const WIDTH = 276;
const MARGIN = 8;

// The left edge for `--menu-x`: `x` clamped so the menu stays inside the viewport.
export function menuLeft(_, x) {
  return Math.max(MARGIN, Math.min(x, innerWidth - WIDTH)) + "px";
}
```

```js
// static/js/actions/page.js

// Focuses the element with this id, if it is on the page.
export function focusId(_, id) {
  document.getElementById(id)?.focus();
}
```

- An action is `export function name(context, a, b) { .. }` at the start of a line: a
  plain function declaration, not `async` (Datastar does not await an action, so a
  value position would get a Promise) and not a generator. Helpers and constants stay
  unexported.
- The first parameter is Datastar's context (`{ el, evt }` destructured, or `_` when
  unused). Datastar passes it; `js!` never does. The other parameters are the arguments.
- The name is also a Rust function, `action::name`: ASCII letters, digits and `_` (no
  `$`), not a Rust keyword, and not one of Datastar's actions (`get`, `post`, `put`,
  `patch`, `delete`, `peek`, `setAll`, `toggleAll`).
- Action files are small: a few functions, a few kilobytes. A bundle is not an action
  file (see [the cost of the check](#the-cost-of-the-check)).

This is not an action, and the check does not find it:

```js
// wrong: an arrow in a constant is not an action
export const menuTop = (_, y) => Math.max(8, y) + "px";
```

## 2. Register them in one entry module

The page loads one entry module, which imports Datastar and registers every export of
every action file with Datastar's `action({ name, apply })`:

```js
// static/js/app.js
import { action } from "datastar";
import * as menu from "./actions/menu.js";
import * as page from "./actions/page.js";

for (const module of [menu, page]) {
  for (const [name, apply] of Object.entries(module)) action({ name, apply });
}
```

- `app.js` is the only script the page loads (`<script type="module">`), instead of the
  Datastar bundle itself. The module graph evaluates in one step: the bundle first,
  then `app.js` registers the actions before Datastar's first scan of the page, so
  `data-init` can call an action. Two separate script tags would not guarantee that.
- The bare specifier `"datastar"` resolves through an import map,
  `<script type="importmap">{"imports":{"datastar":"/assets/datastar-1.0.5.js"}}</script>`,
  so the bundle is loaded once, from one URL (a relative import from `app.js` would
  load a second copy with its own action registry). The import map is an inline script:
  with a Content-Security-Policy, its `sha256` goes into `script-src`.
- Nothing checks that `app.js` imports every action file. A file it misses fails at run
  time, on the first call, with Datastar's `UndefinedAction` in the console.

## 3. Declare the stubs

One `js_stubs!` per action file, in a module named `action`, where `js!` looks for the
stubs:

```rust
mod action {
    locksley::js_stubs! {
        "../static/js/actions/menu.js":
        /// The left edge for `--menu-x`, kept in the viewport.
        fn menuLeft(x: Num) -> Str;
    }
    locksley::js_stubs! {
        "../static/js/actions/page.js":
        fn focusId(id: Str);
    }
}
# mod id {
#     locksley::ids! { search }
# }
# use locksley::Signals;
# #[derive(Default, Signals)]
# pub(crate) struct PageSignals { pub menu_x: i64 }
# mod signal { pub(crate) use super::page_signals::*; }
# fn main() {
#     let markup = locksley::html! {
#         div data-style:left=js!{ @menuLeft($menu_x) } data-init=js!{ @focusId(#search) } {}
#     };
#     assert_eq!(
#         markup.into_string(),
#         r#"<div data-style:left="@menuLeft($menu_x)" data-init="@focusId(&quot;search&quot;)"></div>"#,
#     );
# }
```

- The path is resolved like `include_str!`'s: relative to the file with the macro call
  (here `src/main.rs`, next to `static/`). rustc reads the file, and rebuilds when it
  changes.
- A line is `fn name(arg: Kind, ..) -> Kind;`, the name written as in JS. An argument's
  kind is `Bool`, `Num`, `Str` or `Any`; the return kind is one of those or `Stmts`
  (statements, for an action that only acts). Without `->` the action returns
  statements. Doc comments become the stub's docs.
- The kinds are what the line says: nothing compares them with the JS.

The stub for `menuLeft` is `pub(crate) fn menuLeft(x: impl Arg<Num>) -> Call<Str>`
(with full paths). A stub that does not match its file is a compile error at the stub:

| Mistake | Error |
|---|---|
| no such export | "js_stubs!: no `export function menuLeft(..)` at the start of a line in" the file |
| another number of arguments | "js_stubs!: `menuLeft` in" the file "does not take 1 argument after the context parameter" |
| a missing file | "couldn't read `..`" |
| an unknown kind | "js_stubs!: `Number` is not a kind" |
| a name Datastar uses | "js_stubs!: `post` is one of Datastar's own actions" |
| a Rust keyword as the name | "js_stubs!: `type` is a Rust keyword" |
| two stubs of one name | "the name `menuLeft` is defined multiple times" |

`js!{ @menuLeft($menu_x) }` then checks the name, the arity and the argument kinds of
each call:

| Mistake | Error |
|---|---|
| a misspelt name | "cannot find function `pressStrat` in module `action`" |
| a missing argument | "this function takes 1 argument but 0 arguments were supplied" |
| a wrong kind | "js!: this argument is a `locksley::js::Str`, the function takes a `Num`" |
| a stub no `js!` calls | "function `menuLeft` is never used" (`dead_code`) |

The cases are `compile_fail_datastar/js-stubs-missing-export.rs`,
`compile_fail_datastar/js-stubs-arity.rs`, `compile_fail_datastar/js-stubs-missing-file.rs`,
`compile_fail_datastar/js-stubs-empty-path.rs`,
`compile_fail_datastar/js-stubs-syntax.rs`, `compile_fail_datastar/js-stubs-duplicate.rs`,
`compile_fail_datastar/js-stubs-unknown-function.rs`,
`compile_fail_datastar/js-stubs-wrong-arity.rs`,
`compile_fail_datastar/js-stubs-wrong-kind.rs` and
`compile_fail_datastar/js-stubs-unused-export.rs`.

## What the check does not see

The check scans the file's text; it does not parse JavaScript.

- Comments and strings: an export inside a block comment or a template literal is
  found. In a string in a default value, a comma counts as a separator and a bracket
  changes where the parameter list ends. (Comments in the parameter list are skipped.)
- A regular expression literal in a default value: its commas and brackets count like
  a string's.
- Other forms of a function: a rest parameter (`...rest`) counts as one argument;
  `export default function`, an export broken over lines before the name's `(`, and a
  comment between its words are not found.
- Line ends other than `\n` and `\r\n` (a lone `\r`, U+2028), and whitespace other than
  ASCII (a no-break space): the export is not found, or the space counts as a
  parameter.
- An export without a stub: nothing notices it. (A stub nothing calls is a `dead_code`
  warning.)
- The kinds, the syntax of the file, a second export of the same name (the first one
  counts), and whether `app.js` registers the file.

## The cost of the check

Each stub scans its file in the compiler's `const` interpreter, in the app's build: about
70 ms per stub per 100 KB of file. Near 2 MB rustc stops a scan
(`long_running_const_eval`). Action files of a few kilobytes cost nothing noticeable;
keep them that size, and never point a stub at a bundle.

## What belongs in a JS function

What `js!` has no grammar for: arithmetic, timers, DOM and browser APIs (focus, geometry,
history, `matchMedia`), loops and formatting; each function small, with its constants
beside it. Not: state the server owns, markup, and anything a signal and a comparison
already say.

An action never builds markup from its arguments (`innerHTML`, `insertAdjacentHTML`) and
never evaluates them (`eval`, `Function`, a string passed to `setTimeout`): its arguments
are data, often JSON of Rust values that carry user text. Markup comes from the server.

Why actions and not globals: Datastar compiles each expression with `Function()`, so its
free names are globals, and a module's exports are not. An action is reached as
`@name(..)`, gets `el` and `evt` from Datastar without passing them, and leaves `window`
alone. Datastar documents `action` as plugin API rather than a user feature; the 1.0.5
bundle exports it.
