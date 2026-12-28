# `js!` backend actions: form mode and `retry`

Status: decisions

Issue: #54 (split from #49). Decisions this plan builds on:
[0007](../decisions/0007-js-scope.md) (the grammar grows only when a real template needs
it; no raw text reaches a `Js`), [0003](../decisions/0003-literal-classes-and-ids.md) and
[0004](../decisions/0004-id-references.md) (ids are checked constants, an id reference is
never a string), [0009](../decisions/0009-id-families.md) (id families).

## Summary

- `@post(Route, form)` sends the form around the element as form data instead of signals.
- `@post(Route, form = #edit)` sends the form with that id. The id is checked like every
  other `#name`; a family (`#edit-(id)`), `# "x"` and `#(expr)` work too.
- `@post(Route, retry = never)` turns off Datastar's repeats after a network error;
  `retry` takes Datastar's other values (`auto`, `error`, `always`) too.
- Options are a list after the route, in any order: `@post(Route, form, retry = never)`.
- `form` and `signals` together, an unknown option, a wrong value and a repeated option
  are compile errors.

## 1. What exists

- `syntax/src/js.rs`: `JsCallArgs::Backend { route, option: Option<JsSignalsOption> }`,
  parsed by `backend_args` (one option, `key = word`), checked in `JsChecker::call`.
- `macros/src/js_gen.rs`, `call`: reads the option a second time and emits
  `js::backend(Action, route, Send::All | Send::None)`.
- `locksley/src/js.rs`: `Send`, `Action`, `backend`, which writes the text.
- `fmt/src/layout.rs`, `js_expr`: prints the one option.
- Tests: `backend_actions` in `locksley/tests/js.rs`,
  `compile_fail_datastar/js-actions.rs`, unit tests in `syntax/src/js.rs`,
  `syntax/tests/corpus/js.txt`, `fmt/tests/corpus/cases/js.rs`.

## 2. What Datastar 1.0.5 does

Read from the release bundle (sha256 `7380e034..`, the file `just datastar-extract 1.0.5`
downloads) and run in Firefox 162 and Chromium 159 against a small server that logs the requests. The action's second argument is destructured as

```text
{selector, headers, contentType = "json", filterSignals: {include = /.*/, exclude = /(^|\.)_/} = {},
 openWhenHidden, payload, requestCancellation = "auto", retry = "auto", retryInterval = 1000,
 retryScaler = 2, retryMaxWait = 30000, retryMaxCount = 10}
```

- **`contentType`** is `"json"` or `"form"`; anything else throws.
- **`selector`** is read only in form mode: `document.querySelector(selector)`, else
  `el.closest("form")`. No form found throws `FetchFormNotFound`.
- **`filterSignals` and `payload` are read only in JSON mode.** A form post sends no
  signals, whatever the filter says.
- In form mode a form without `novalidate` is validated first; an invalid form shows the
  browser's messages and nothing is sent. The clicked submit button's `name` and `value`
  are sent too.
- While a form request runs, the browser's own submit of **that form** is prevented, so a
  submit button inside the form whose click always runs the action needs no `__prevent`.
  Every other submit button does, or the browser submits its form as well: the action is
  in an `if`, the handler has `__debounce`, `__delay`, `__throttle` or `__viewtransition`, `form = #id` names another form
  than the button's, or the button has `formnovalidate`.
- `closest("form")` ignores the button's HTML attribute `form`: a button outside the form
  needs `form = #id`.
- The body is `application/x-www-form-urlencoded`, or multipart when the form has
  `enctype="multipart/form-data"`. `@get` and `@delete` put the fields in the query
  string.
- **`retry`** is compared with three words; `"auto"` is the default and matches none:

  | Value | Repeats after |
  |---|---|
  | `auto` | a network error |
  | `error` | a network error, a 4xx or 5xx answer |
  | `always` | a network error, every answer but 200, 204 and 3xx, the end of an event stream |
  | `never` | nothing |

  (`@get` is also sent again when a hidden tab is shown again, whatever `retry` says:
  that is `openWhenHidden`.)

  So the issue's "retries a failed request" holds for network errors only: an HTTP error
  is not repeated by default. The repeat is still wrong for a one-shot write, whose first
  request may have arrived.

## 3. Design

### Grammar

```text
backend-args = rust-expr ("," option)*
option       = name ["=" value]
```

The value is any `js!` value to the parser (`JsExpr`), so the formatter handles calls
that do not compile and a later option (`openWhenHidden = true`) needs no new syntax.
`JsCallArgs::Backend { route, options: Vec<JsBackendOption> }`, where `JsBackendOption`
has `comma`, `key` and `value: Option<(Tok<Eq>, JsExpr)>`. `JsSignalsOption` goes.

A trailing comma stays an error, as today.

### Meaning

One function in `syntax/src/js.rs` knows the options:

```rust
pub fn backend_options<'a>(action: &Ident, options: &'a [JsBackendOption])
    -> Result<BackendOptions<'a>, Vec<Diagnostic>>;

pub struct BackendOptions<'a> { pub send: BackendSend<'a>, pub retry: BackendRetry }
pub enum BackendSend<'a> { AllSignals, NoSignals, Form(Option<&'a IdRefItem>) }
pub enum BackendRetry { Auto, Error, Always, Never }
```

The check reports its errors, codegen uses its result (and emits the placeholder on
`Err`). The rule "`@get` states what it sends" moves into it. The id's own rules
(checkable name, family shape) stay in `JsChecker::id`, which `JsChecker::call` runs on
an id option value. A later option is a match
arm and a field here, a parameter and a line of text in the runtime.

### Rendered text

| Template | Text |
|---|---|
| `@post(R, form)` | `@post("/r", {contentType: "form"})` |
| `@post(R, form = #edit)` | `@post("/r", {contentType: "form", selector: "#edit"})` |
| `@post(R, retry = never)` (`error` and `always` alike) | `@post("/r", {retry: "never"})` |
| `@post(R, retry = auto)` | `@post("/r")` |
| `@post(R, retry = never, form)` | `@post("/r", {contentType: "form", retry: "never"})` |
| `@put(R, signals = none, retry = never)` | `@put("/r", {filterSignals: {include: /^$/}, retry: "never"})` |

The runtime writes the keys in one fixed order. The selector is `#` and the id escaped as
a CSS identifier (every ASCII character outside `[A-Za-z0-9_-]`, a leading digit, a digit
after a leading `-` and a lone `-` as `\<hex> `), then JSON: `# "a.b"` must not select
the class `b`.

The runtime needs the id's text, not the JSON that `js::id` gives:

```rust
pub enum Send { All, None, Form(Option<FormId>) }
pub enum Retry { Auto, Error, Always, Never }
pub struct FormId(String);                                   // the escaped selector
pub fn form_name(name: &str) -> FormId;                      // `#name`, `# "x"`
pub fn form_id<T: JsId + Display + ?Sized>(id: &T) -> FormId; // a family, `#(expr)`
pub fn backend<R: Route + ?Sized>(action: Action, route: &R, send: Send, retry: Retry) -> Js<Stmts>;
```

`JsId` stays as it is, so `strict-values` holds for `form = #(expr)` too. In codegen the
literal and the value function are parameters of the one function that expands an id, so
the `const` check of `#name` is shared.

### Errors

| Template | Message | Help |
|---|---|---|
| `@post(R, headers = x)` | `` `@post` has no option `headers` `` | `` the options are `signals = all\|none`, `form`, `form = #id` and `retry = auto\|error\|always\|never` `` |
| `@post(R, { .. })`, `@post(R,)` | `` expected an option of `@post` after `,` `` | the same |
| `@post(R, signals = some)`, `signals` | `` `@post` takes `signals = all` or `signals = none` `` (as today) | as today |
| `@post(R, form = "#edit")` | `` `@post` takes `form` or `form = #id` `` | `` `form` sends the form around the element, `form = #id` the form with that id `` |
| `@post(R, retry = sometimes)`, `retry` | `` `@post` takes `retry = auto`, `error`, `always` or `never` `` | what each of `auto`, `error` and `always` repeats |
| `@post(R, form, signals = none)` | `` `@post` sends a form or signals, not both `` | `` leave out `signals`: with `form`, Datastar sends the form's fields and no signals `` |
| `@post(R, form, form)` | `` `form` is given twice `` | |
| `@post(R, form signals = all)` | `` unexpected token in `@post(..)` `` (as today) | the options, as above |

`form =` without a value is the value parser's error. `@get(R)` and
`@get(R, retry = never)` keep today's error, whose help also names `@get(Route, form)`;
`@get(R, form)` compiles.

### Formatter

`, ` between options, ` = ` around the `=`, `form` alone. A call is never broken over
lines, as today: a statement that does not fit stays on one line of its own.

## 4. Where each rule lives

- Options, their values, how they combine: `backend_options` in `syntax/src/js.rs`.
- Their JavaScript text and the selector's escaping: `backend` in `locksley/src/js.rs`.
- The bundle: `extract_facts` in `syntax/tests/datastar_table.rs` also asserts that the
  bundle still destructures `contentType`, `selector`, `filterSignals` and `retry` and
  compares with `"form"`, `"error"`, `"always"` and `"never"`, and that `retry`
  defaults to `"auto"`. So a Datastar bump that renames one fails in
  `just datastar-extract`. No facts are stored.

## 5. Tests

- `locksley/tests/js.rs`: the rendered table above, a family id, `#(expr)`, ids that need
  escaping, `@get(R, form)`, and a whole attribute in `html!`.
- `compile_fail_datastar/js-action-options.rs`: one line per error above, plus an
  undeclared id in `form = #edti` (rustc's error), an uncheckable name (`form = #Edit`) and
  a family without a value (`form = #edit-()`).
- `compile_fail_strict_datastar/js-id-string.rs`: `form = #(name)` with a `String`.
- `syntax/src/js.rs` unit tests: valid calls and the messages.
- `syntax/tests/corpus/js.txt` (round trip) and `fmt/tests/corpus/cases/js.rs`: calls with
  several options, unformatted; `fmt/tests/rules.rs`: a comment between options.

## 6. Docs

- `book/src/reference/js.md`, "Backend actions": the options, and the form with several
  submit buttons as a doctest, with the cases that need `__prevent` and the indicator
  (section 8). `book/src/how-to/axum.md` says that `@get` states `signals` or `form`, and
  links it.
- `book/src/reference/coming-from-maud.md`: a row for `form = "#edit"`, with its form in
  `book-tests/tests/sync.rs`.
- Decision 0007 is extended (options, why an id, why only `never`), ARCHITECTURE.md gets
  "a backend action option" under "Where to change X".

## 7. Commits

1. `docs(changes): plan for action-options`
2. `feat(js)!: form mode and retry for backend actions`: everything in sections 3 to 5 and
   the js! reference.
   Breaking for users of `locksley-syntax` only (`JsCallArgs::Backend`,
   `JsSignalsOption`). Done when `@post(R, form, retry = never)` renders its options
   object and `just check-all` passes.
3. `docs: decisions and docs for action-options`: section 6, and this file goes.

## 8. Risks

- Other branches change `syntax/tests/datastar_table.rs` or the book's tables: small
  rebase conflicts.
- With `data-indicator`, an invalid form leaves the indicator on: 1.0.5 counts the start of
  the request, then returns without an end, so the count never reaches zero again, not
  even after a later valid request. Datastar's bug, not ours to work around; the book
  notes it.

## 9. Questions

- **Q1, the spelling of form mode.** (a) `form` and `form = #id`; (b) `body = form`;
  (c) Datastar's `contentType = form, selector = ..`. Call: (a), the issue's; short, and
  `selector` without `contentType` cannot be written.
- **Q2, the selector.** (a) an id; (b) a selector string; (c) both. Call: (a). A string
  would be an unchecked id reference, which 0004 rules out, and a form that another
  element submits can have an id. A selector that is no id stays out until a template
  needs it.
- **Q3, `form` with `signals`.** (a) error; (b) accept and ignore. Call: (a), also for
  `signals = none`: Datastar ignores the filter in form mode, and `form` alone says it.
- **Q4, `retry` values.** (a) `never`; (b) all four. Call: (a); vetoed by the user, now
  (b): Locksley covers Datastar as completely as it can.
- **Q5, `@get(R, form)`.** (a) allowed; (b) needs more. Call: (a). It states what is sent,
  and a GET form puts its fields in the query string in plain HTML too.
- **Q6, breaking long calls over lines.** (a) keep one line; (b) one option per line.
  Call: (a). Calls of app functions with many arguments stay on one line too; one rule
  for both, and option names are short.

## Decision log

(T) marks what a template author sees.

Plan:

1. (T) Q1: form mode is `form` (the form around the element) or `form = #id`. The issue's
   spelling; it cannot be half written, unlike Datastar's `contentType` and `selector`.
2. (T) Q2: the form is named by an id (`#edit`, `#edit-(id)`, `# "x"`, `#(expr)`), never by
   a selector string, which would be an unchecked id reference (0004).
3. (T) Q3: `form` with `signals = ..` is an error, also with `none`: Datastar ignores the
   filter in form mode.
4. (T) Q4 (vetoed, 2026-12-28): `retry` takes all of Datastar's values, `auto`, `error`,
   `always` and `never`, not only `never`: Locksley covers Datastar as completely as it
   can. `auto` is Datastar's default and renders nothing, like `signals = all`.
5. (T) Q5: `@get(Route, form)` compiles: it states what is sent. The fields go into the
   query string, as in a plain GET form.
6. (T) Q6: the formatter keeps a call on one line, with several options too, like calls of
   app functions.
7. Plan review: all findings were real and are in the text above (the way from an id to
   the selector, the cases that need `__prevent`, the id check of `form = #id`).

`feat(js)!: form mode and retry for backend actions`:

8. (T) The error of `@get` without `signals` or `form` has one more help line, which names
   `@get(Route, form)`.
9. (T) A trailing comma after the last option stays an error, as before.
10. An option's value is parsed as any `js!` value and judged in the check, so the formatter
    formats calls with wrong options and a later option needs no new syntax.
11. The bundle test is an assertion in `extract_facts`, which only runs on a Datastar bump;
    CI has no bundle, and a facts table for options is out of scope.
12. Accepted nit: `form = #(x)` with an `x` that is neither an id nor `Display` gets rustc's
    error for `Display` as well as Locksley's.
13. Accepted nit: `form = # ""` compiles and fails in the browser, as `# ""` does elsewhere
    in `js!`.
14. The one review of the code commit covered the whole branch (it is the only code
    commit) and had no critical findings or warnings, so there was no second round.
15. After the veto of Q4 a fresh reviewer went over the whole branch: no critical findings.
    Its two warnings (what `always` repeats, more modifiers that need `__prevent`) and two
    nits are fixed.
16. The behaviour in section 2 and the book's `__prevent` cases ran in Firefox 162 and
    Chromium 159 with the same results: what each `retry` value repeats, the stop after 10
    repeats, the browser's own submit in every listed case, the stuck indicator. One
    difference: with `form = #id` for another form and no `__prevent`, Firefox sends the
    action twice, because the native submit cancels the request and `auto` repeats it. The
    book's advice covers it.
