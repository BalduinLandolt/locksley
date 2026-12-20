# Check JS actions in `build.rs`

What does not fit a `js!` expression is a JS function in the app's action directory (for
example `static/js/actions/`), registered as a Datastar action and called from `js!` as
`@name(args)`. `locksley-build` turns the files into Rust stubs, so rustc checks every
call.

## 1. Write the action files

Each `*.js` file of the directory is an ES module whose exports are actions:

```js
// static/js/actions/menu.js
const WIDTH = 276;
const MARGIN = 8;

/**
 * The left edge for `--menu-x`: `x` clamped so the menu stays inside the viewport.
 *
 * @param {number} x the pointer's or the trigger's left edge
 * @returns {string} a CSS length
 */
export function menuLeft(_, x) {
  return Math.max(MARGIN, Math.min(x, innerWidth - WIDTH)) + "px";
}
```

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

The rules, each a build error with file, line and column:

- An export is `export function name(context, a, b) { .. }`: a plain function
  declaration, not `async` (Datastar does not await an action, so a value position
  would get a Promise) and not a generator. Default exports, `export const` (also with
  an arrow), classes, `export { .. }`, re-exports and `export *` are errors; helpers
  and constants stay unexported.
- The first parameter is Datastar's context, `{ el, evt, error, cleanups }`
  destructured (any of them, shorthand only) or one name (`_` when unused). Datastar
  passes it; `js!` never does. The other parameters are the arguments: plain names, no
  default values, no rest parameter, no destructuring.
- The name is also a Rust function, `action::name`: ASCII letters, digits and `_` (no
  `$`), not a Rust keyword, and not one of Datastar's actions (`get`, `post`, `put`,
  `patch`, `delete`, `peek`, `setAll`, `toggleAll`, `clipboard`, `fit`, `intl`). A name
  exported twice, in one file or two, is an error.
- JSDoc gives the kinds. `@param {number} x` (also `@arg`, `@argument`), `{string}` and
  `{boolean}` are `Num`, `Str` and `Bool`; `{*}` (or `{any}`) and a parameter without a
  type are `Any`. `@returns` (or `@return`) takes the same types or `{void}` (or
  `{undefined}`), which means statements; without `@returns`, a function with a
  `return <value>` returns `Any`, else statements. Any other type, a type after the
  name (`@param x {number}`), a `@param` naming no argument, and a `@returns` that
  contradicts the body are errors. The JSDoc block is the `/** .. */` before the
  `export`; other comments may stand between. Its first paragraph becomes the stub's
  doc comment, as one line of plain text.
- File names use ASCII letters, digits, `.`, `_` and `-` (they appear in the generated
  Rust).

This is not an action, and `js!` would not find it:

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

## 3. Generate the stubs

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

`.entry("static/js/app.js")` makes the build fail when `app.js` does not import an
action file (relative `import` specifiers, resolved against `app.js`); without the
import the page would fail at run time with Datastar's `UndefinedAction`. The build
reruns when a file in the directory or the entry module changes.

## 4. Include them

```rust,ignore
/// The stubs, as an app includes them: `js!` resolves `@name(..)` to `action::name`.
mod action {
    include!(concat!(env!("OUT_DIR"), "/actions.rs"));
}
```

The stub for `menuLeft` is `pub(crate) fn menuLeft(x: impl Arg<Num>) -> Call<Str>`
(with full paths), so `js!{ @menuLeft($menu_x) }` checks the name, the arity and the
argument kinds:

| Mistake | Error |
|---|---|
| a misspelt name | "cannot find function `pressStrat` in module `action`" |
| a missing argument | "this function takes 1 argument but 0 arguments were supplied" |
| a wrong kind | "js!: this argument is a `locksley::js::Str`, the function takes a `Num`" |
| an export no `js!` calls | "function `menuLeft` is never used" (`dead_code`) |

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
