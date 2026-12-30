# `js!`: the remaining options of the backend actions

Status: decisions

Issue: #64. Builds on [0007](../decisions/0007-js-scope.md) (`js!` is a small checked
language), [0002](../decisions/0002-strictness-rule.md) (strict about names, permissive about
values), [0004](../decisions/0004-id-references.md) and
[0015](../decisions/0015-raw-text.md) (`locksley::json`).

## Summary

`@get`, `@post`, `@put`, `@patch` and `@delete` take the eight options of Datastar 1.0.5 that
`js!` does not know yet:

```rust
button data-on:click=js!{ @post(Save, payload = { title: $title, draft: true }) } { "Save" }
button data-on:click=js!{ @delete(book, headers = { "X-CSRF-Token": token }, retry = never) } { "Delete" }
div data-init=js!{
    @get(Stock, signals = none, retry = always, retryInterval = 500, retryMaxCount = 1_000)
} {}
div data-init=js!{ @get(Preview, signals = none, requestCancellation = cleanup) } {}
```

- `openWhenHidden` takes a `Bool`; `requestCancellation` takes `auto`, `cleanup` or `disabled`.
- `retryInterval`, `retryScaler`, `retryMaxWait` and `retryMaxCount` take a `Num`; the two times
  are milliseconds.
- `payload` takes any value, an object `{ name: value }`, or `json(&value)` for a `Serialize`
  value. It replaces the signals, so it excludes `signals` and `form`.
- `headers` takes an object whose names are checked.
- Objects exist only as the value of these two options (and nested in a payload).

One template that compiles today stops compiling: an app function `@query(..)`. One renders differently: an `f64` in `js!` that is
infinite or NaN (commit 0).

## 1. What exists

- `syntax/src/js.rs`: `backend_args` parses `, name [= value]` into `JsBackendOption { comma,
  key, value: Option<(Eq, JsExpr)> }`; `backend_options` gives the meaning
  (`BackendOptions { send, retry }`) and is the only place that judges options, called by the
  check (`JsChecker::call`) and by codegen. `primary` rejects `{` ("objects are not part of
  `js!`").
- `macros/src/js_gen.rs`, `JsGenerator::call`: calls `::locksley::js::backend(Action, route,
  Send, Retry)`.
- `locksley/src/js.rs`: `backend` writes `@post("/x", {..})`, only with options that are not
  Datastar's defaults; the kinds and their `on_unimplemented` traits; `ToJs`.
- `locksley/src/raw_text.rs`: `json(value) -> Json`, JSON text safe in a script. The feature
  `datastar` turns `json` on.
- `fmt/src/layout.rs`, `js_expr`: prints options through `Sink`, on one line.
- Tests: `compile_fail_datastar/js-action-options.rs`, `locksley/tests/js.rs`
  (`backend_action_options`), `macros/src/lib.rs` (expansions), `syntax/tests/corpus/js.txt`,
  `fmt/tests/rules.rs`, `fmt/tests/corpus/cases/js.rs`, `generated-tests` (`templates.rs`,
  `json.rs`), `syntax/tests/datastar_table.rs` (`extract_facts`: option names and words).

## 2. What Datastar does

Read from `library/src/plugins/actions/fetch.ts` of the pinned release, and run with the pinned
bundle in Chromium and Firefox:

- `openWhenHidden`: default `false` for `@get`, `true` for the others. When false, hiding the tab
  aborts the request and showing it sends the request again.
- `requestCancellation`: `auto` aborts a running request with the same method and URL; `cleanup`
  also aborts when the element or its attribute goes away, and when the same attribute sends
  another request with the same action, whatever its URL; any other value aborts nothing, and
  `disabled` is the documented word for that (type `FetchArgs`). The URL is the action's
  argument, so two requests that differ only in their payload abort each other. An `AbortController` cannot be
  written in `js!`.
- The wait before the first repeat is `retryInterval`; each later one is multiplied by
  `retryScaler`, at most `retryMaxWait`. After `retryMaxCount` repeats Datastar gives up. A stream
  that ends normally resets the wait but not the count, so a long-lived stream with `retry =
  always` ends after 10 repeats unless `retryMaxCount` is higher. A fraction as `retryMaxCount`
  rounds up. Only `undefined` gives a default: `null` counts as 0 repeats or no wait. An SSE
  `retry:` line replaces `retryInterval`.
- With `retry = never` nothing reads the four tuning options.
- `payload` replaces the filtered signals; for `@get` and `@delete` it goes into the query string
  as `datastar=..`. In form mode it is ignored. `payload: undefined` counts as absent: every
  signal is sent, by `@get` in the URL.
- `payload` and `headers` are evaluated once, when the action runs. A repeat, and a `@get` sent
  again because its tab is shown again, sends the old values, while `signals` are read afresh.
  They are also read outside Datastar's peeking, so in `data-effect` a signal in them makes the
  effect run again.
- An object literal in JavaScript takes `"__proto__": x` as the prototype: the field is not sent.
- `headers` is copied over Datastar's own (`Accept`, `Content-Type`, `Datastar-Request`) by exact
  name (`Content-Type` only where the request has a body; in form mode Datastar sets it last,
  except for a multipart form). Another case (`accept`) leaves both, and the browser joins them: `Content-Type:
  application/json, x/y`. On a repeat Datastar sets `last-event-id`. The browser drops forbidden
  names (`Cookie`) without an error. Numbers and booleans become their text, `null` and
  `undefined` become `"null"` and `"undefined"`. A value with a character above U+00FF or a line
  break inside makes `fetch` throw; Datastar treats that as a
  network error, repeats, and then reports `FetchFailed`.

## 3. Design

### 3.1 Grammar

```text
option       = name ["=" option-value]
option-value = object | value
object       = "{" [field ("," field)* [","]] "}"
field        = (name | string) ":" option-value
```

AST: `JsBackendOption::value` becomes `Option<(Tok<Eq>, JsData)>` with

```rust
pub enum JsData { Value(JsExpr), Object(JsObject) }
pub struct JsObject { pub brace: Delim<Brace>, pub fields: Punctuated<JsField, Tok<Comma>> }
pub struct JsField { pub name: JsFieldName, pub colon: Tok<Colon>, pub value: JsData }
pub enum JsFieldName { Ident(Tok<Ident>), Str(Tok<LitStr>) }
```

An object is not a `JsExpr`, so it cannot appear in a comparison, an assignment or an app
function's argument, and no rule has to say so. The parser accepts an object after any option;
`backend_options` judges it. Elsewhere `{` stays "objects are not part of `js!`", with a help that
names `payload` and `headers`.

**Reuse for #17:** the filter objects of `data-json-signals` and `data-on-signal-patch-filter`
can take the same `JsObject`: its parser (`js::object`), walk, formatter function and runtime
writer do not depend on the actions. Names are always written as JSON strings, which Datastar's
`JSON.parse` of those attributes needs. #17 would add only its check (fields `include` and
`exclude`, values without signals).

### 3.2 Check (`backend_options`)

| Template | Error |
|---|---|
| `retryInterval` | `` `retryInterval` needs a value `` / help `` write `retryInterval = 500` `` |
| `retryInterval = { .. }` | `` `retryInterval` takes one value, not an object `` / the same help |
| `requestCancellation = "auto"` | `` `@post` takes `requestCancellation = auto`, `cleanup` or `disabled` `` / help with the three meanings |
| `retry = never, retryInterval = 5` | `` `retryInterval` does nothing with `retry = never` `` / help `leave out one of them` |
| `payload = $x, form` | `` `@post` sends signals, a form or a payload: only one of them `` / help |
| `headers = h` | `` `headers` takes an object `` / help `` write `headers = { "X-Name": value }` `` |
| `headers = { "X Name": 1 }` | `` `X Name` is not a header name `` / help with the allowed characters |
| `headers = { accept: "a/b" }` | `` the header `accept` is Datastar's own `` / help: Datastar sets the four names to what it sends and can read |
| `headers = { Cookie: "a" }` | `` the browser does not let a page set the header `Cookie` `` / help |
| `{ a: 1, a: 2 }` | `` `a` is given twice `` (header names without regard to case) |
| `retryInterval = null`, `openWhenHidden = null` | `` `retryInterval` takes a number, not `null` `` / help `leave the option out for Datastar's default` |
| `{ "__proto__": 1 }` (payload or header) | `` `__proto__` cannot be a name: JavaScript reads it as the object's prototype `` |
| `headers = { "X-A": { b: 1 } }` | `` a header takes one value, not an object `` |

`form, signals = none` had "sends a form or signals, not both"; it gets the message for three.
Every option but `form` has the no-value error, and every option but `payload` and `headers` the
one for an object. The rule for `retry = never` runs after the loop, so the order of the options
does not matter. Names are compared as written in JSON (`a` and `"a"` are the same, `r#type` is
`type`). `JsChecker` visits every value inside an object (members, signals, ids, string
suffixes), and a string name with a suffix is an error as elsewhere.

`@get` accepts `payload` as what it sends; its help gains that form.

### 3.3 Kinds (rustc)

Runtime traits with `on_unimplemented`, as for the operators: `OptionBool` (`Bool`, `Any`),
`OptionNum` (`Num`, `Any`), `HeaderValue` (`Bool`, `Num`, `Str`, `Any`), `PayloadValue` (these and
`Data`). A new kind `js::Data` stands for an object or a `locksley::json(..)` value
(`impl ToJs for Json`). It works in `? :` with another `Data`, or before an `Any` such as `null`, and matches nothing else, so
`$title = json(&x)` stays an error. The note of `ToJs` names `locksley::json(&value)` for a payload.

### 3.4 Output

Codegen calls `backend(action, route, Options::new(send).headers(..).retry(..))`: one method per
option, whose name is the option's in snake case and whose JavaScript text the runtime writes, so
no text comes from the macro. Only written options are called, in one fixed order whatever the
template's: `send` or `payload`, `headers`, `openWhenHidden`, `requestCancellation`, `retry`,
`retryInterval`, `retryScaler`, `retryMaxWait`, `retryMaxCount`. The words that are Datastar's
default (`auto`) are not written; a `Bool` or `Num` is written as given.

```text
@post("/books", {payload: {"title": $title, "draft": true}, headers: {"X-CSRF-Token": "t"}})
```

A call, a member, a conditional, `&&` or `||` in a payload (at the top or in a field) is written `.. ?? null`,
with parentheses where the operator needs them, so an app function that returns nothing sends
`null`, not every signal. The runtime decides by the value's precedence, which a `Js` built
elsewhere carries too; its kind would miss `$a ? "x" : @f()`. A number that is not finite is
written `Infinity`, `-Infinity` or `NaN` in all of `js!` (as `null` JavaScript counted it as 0), so
`retryMaxCount = f64::INFINITY` means what it says. `json` text gets `;` as `\u003b`
like every other string in `js!`.

`signals = [$q, $_page]` becomes `filterSignals: {include: /^(q|_page)(\.|$)/, exclude: /\._/}`.
Datastar tests the path of each value (`filter.tag` inside an object), so `(\.|$)` takes a listed
signal whole and not `q2`. `exclude` is written only if a listed name starts with `_`; otherwise
Datastar's default does the same. The names come from `Signal`s, never from text; an empty list is
`signals = none`.

### 3.5 Formatter

`{ title: $title, "x": 1 }` with one space inside the braces, `{}` when empty. A trailing comma
stays as written. A backend action with options that does not fit on its line, or whose one line a
comment or a Rust value breaks, gets a line for the route and for each option; an object in it that
still does not fit gets a line for each field. This applies to the options of today too.

## 4. Where each rule lives

- Option names, words, exclusions, header names: `locksley_syntax::js` (`backend_options`, one
  const table each for Datastar's and the browser's headers).
- Kinds and JavaScript text: `locksley::js`.
- `extract_facts` checks the new names, the words `auto` and `cleanup`, and the default `auto` of
  `requestCancellation` against the bundle at a Datastar bump. `disabled` is only in the release's
  type, which the bundle does not have.

## 5. Tests

- `syntax/src/js.rs`: valid bodies, each error of 3.2; `syntax/tests/corpus/js.txt`: round trip.
- trybuild `compile_fail_datastar/js-action-options.rs` (scalar options),
  `js-action-objects.rs` (payload, headers, kinds).
- `locksley/tests/js.rs`: output per option, order, defaults, precedence of `?? null`, `json`.
- `macros/src/lib.rs`: expansions. `fmt/tests/rules.rs` and the corpus case `js.rs`.
- `generated-tests`: options and objects in `templates.rs`; strings in a payload, a header value
  and `json` survive in `json.rs`.
- In particular: `f64::INFINITY` and `null` as options, `__proto__`, `""` as a header name,
  duplicates across spellings, `retryInterval` before `retry = never`, `?? null` on a call in a
  branch and in a field, errors inside a nested object.
- By hand: the rendered attributes with the pinned bundle in Chromium and Firefox.

## 6. Docs

`book/src/reference/js.md`: grammar, the kind `Data`, options table, objects, the statements about
10 repeats and hidden tabs, and the traps: units; `openWhenHidden = false` on a write; header
characters, `null` and `undefined`; payload and headers are a snapshot, subscribe an effect, and do
not tell two requests to one URL apart; `json` loses integers above 2^53 and a `__proto__` key. The
book page `reference/formatting.md` gets the rule of 3.5. The
API doc of `json` and [0015](../decisions/0015-raw-text.md) name the second use. Then `coming-from-maud.md` if a rule belongs there, the sentence
about request defaults in `explanation/datastar-with-locksley.md`, ARCHITECTURE.md, and 0007
revised: the options, and the rule for growth. New wording: "The grammar covers what the pinned
Datastar release takes as an option or value; beyond that it grows only when a real template
needs it. Larger logic goes to a JS file."

## 7. Commits

0. `fix(js)!: write infinite and NaN numbers as JavaScript does`.
1. `feat(js)!: add the cancellation and retry tuning options`: six options, the runtime's
   `Options`. Done when each renders and each error of 3.2 that concerns them is pinned.
2. `feat(js)!: add payload and headers to the backend actions`: objects, `js::Data`. Done when
   3.1 to 3.5 hold and the browser check passes.
3. `feat(js)!: add the backend action `@query``.
4. `feat(js)!: send a list of signals with a backend action`.
5. `docs: decisions and docs for js-action-options` (cleanup).

Commits 1, 2 and 4 are breaking only for users of the `locksley-syntax` API (changed public types);
the footers say so. Commit 3 reserves the name `query` in templates.

## 8. Complexity

The questions of 0019 answered with "yes":

- **1, a second way to write something:** `payload = { .. }` and `payload = json(&value)`. Only the
  object can hold signals, and only `json` takes a type the handler already has.
- **1, a second way:** `signals = [$q]` and `payload = { q: $q }` send the same body. The list is read
  again when a request is repeated; the payload can rename and compute.
- **1, looks like a form that exists:** the list looks like an array but holds only signals; an array
  elsewhere is an error that names `json`.
- **1, looks like a form that exists:** the object looks like JavaScript's but has no shorthand,
  spread or computed names; each of these is an error where it is written.
- **1, a second way:** `signals = []` means `signals = none`; an error would reject only a spelling.
- **2, rejected although it would render correctly:** `null : json(&a)` (17: the kind of the first
  branch counts), tuning with `retry = never` (4: the option would be ignored silently), `Accept` in
  Datastar's own spelling (8).
- **4, a copy to keep in sync:** the headers Datastar sets (`extract_facts` notices when one is gone
  from the bundle) and the headers a browser drops (nothing notices; a missing name is only
  unchecked). Without them a header is lost silently.
- **4, a copy:** the names of the backend actions and Datastar's default `exclude`; `extract_facts`
  compares both with the bundle.
- **6, more than a template needs today:** all eight options, `@query` and
  signals that hold objects in a list, because the pinned release is covered
  in full.
- **7, something new to know:** `query` is reserved, and a list sends a local signal that `all` leaves
  out.

## 9. Risks

- `cli-checks-b` changes the check pass and moves code in `syntax/`: expect a rebase.
- The browser's list of forbidden headers can grow; a missing name is only unchecked.

## 10. Questions

- **Q1 Spelling.** Datastar's names or snake case? *Datastar's*: they are its options with its
  meaning, searchable in its docs, as `evt.pointerType` is. `signals` and `form` have names of
  their own because their form differs from Datastar's.
- **Q2 Unit of the times.** Milliseconds or `2s`? *Milliseconds*: the value is any `Num`, also a
  signal or a Rust value, where a suffix cannot be written; two forms for one option need a rule
  each.
- **Q3 `requestCancellation`.** *All three words*; the type in the release names `disabled`.
- **Q4 Tuning with `retry = never`.** *Error*: the options contradict each other and one is
  silently ignored; the check is one line.
- **Q5 Odd numbers.** A fraction or a negative number is *not checked*: harmless, and only a
  literal could be. The literal `null` is *an error*, also as a branch of
  `? :`, and a number that is not finite is written as JavaScript writes it: as `null` both would
  turn the repeats off, the opposite of what they say.
- **Q6 Structured payload.** Object syntax, `Serialize` value, or both? *Both*: only the object
  can hold signals, and a handler that reads a struct needs an object; `json(&value)` exists and
  costs one impl.
- **Q7 Where objects are allowed.** *Only in these options*: a type of its own instead of a
  `JsExpr` keeps every other rule unchanged.
- **Q8 Object names.** *Identifier or string, no shorthand*: `{ $title }` saves little and needs
  a rule for `$(expr)`.
- **Q9 Header values.** Only `Str`? *Also `Num` and `Bool`*: the browser writes them as text, and
  `book.id` should work without `.to_string()`.
- **Q10 Headers to reject.** *Two groups, without regard to case*: those Datastar sets (`Accept`,
  `Content-Type`, `Datastar-Request`, `Last-Event-ID`), because they describe what it sends and can
  read (and are joined into an invalid value in another case); and those the browser drops silently (the Fetch
  standard's forbidden names, `Proxy-*`, `Sec-*`). Way out: a quoted attribute name.
- **Q11 Header value characters.** *Documented, not checked*: the browser reports it, and most
  values are not literals.
- **Q12 Payload that is `undefined`.** *`?? null` on calls, members and conditionals, `&&` and `||`*: otherwise a function that
  forgets its `return` puts every signal into a `@get`'s URL.
- **Q13 `@query` and a signal list for `signals`** (comment on #64). *Both in scope*: orchestrator's
  call, confirmed by the user.
- **Q14 Spelling of the list.** `($a, $b)`, `[$a, $b]` or `$a`? *`[$a, $b]`*: `(..)` in `js!` holds a
  Rust expression, so `($a)` would look like something else; one signal is `[$a]`.
- **Q15 An `exclude` form.** *No*: a list already says what is sent, and "all but these" sends a
  signal added later without anyone deciding it.
- **Q16 A listed local signal.** *It is sent*: naming it is the explicit wish. Datastar's default
  `exclude` would drop it silently; an error would leave only `payload`, which is a snapshot. `_`
  names inside a listed object stay out, as with `all`.

## Decision log

**T** marks what a template author sees.

Complexity (0019)

1. The "yes" lines of section 8.

Questions

2. **T** Options have Datastar's names, times are milliseconds (Q1, Q2).
3. **T** All three words of `requestCancellation` are accepted (Q3).
4. **T** A tuning option with `retry = never` is an error (Q4), the only one for that option.
5. **T** A literal `null` as an option or a header is an error, also as a branch of `? :`. Fractions and
   negative numbers are not checked (Q5).
6. **T** `payload` takes an object, one value or `json(&value)` (Q6); objects are allowed only in
   `payload` and `headers` (Q7), with identifiers or strings as names and no shorthand (Q8).
7. **T** Header values are `Str`, `Num` or `Bool` (Q9); their characters are documented, not checked
   (Q11).
8. **T** Headers that Datastar sets and headers that the browser drops are errors, in any case (Q10).
   Rejected: allowing `Accept` in exactly Datastar's spelling. It works, but Datastar reads only the
   types it asks for, and a rule that depends on upper case is hard to explain.
9. **T** A payload value that may be `undefined` ends in `?? null` (Q12).
10. **T** `@query` and a signal list are part of this change (Q13, orchestrator's call, confirmed by
    the user).

Plan review

11. **T** A payload is a snapshot of the signals (documented). JavaScript getters would make it
    current, but a repeated write should send what the user saw when clicking.
12. Rejected: `JSON.parse("..")` around `json(..)` to keep a `__proto__` key. It makes every payload
    harder to read for a key no real data has; the book says so.

Numbers

13. **T** Infinite and NaN numbers are fixed in `ToJs for f64`, for all of `js!`, not at the option:
    `$ratio < f64::INFINITY` had the same mistake.

Cancellation and retry

14. **T** `@post(X, a = 1 * 2)` names the operator, as elsewhere in `js!`.
15. Accepted: `retryInterval = f64::INFINITY` repeats at once (the browser's `setTimeout`), and a
    `null` built in Rust (`let n = js!{ null }`) is not seen by the check.

Payload and headers

16. **T** The kind is `js::Data`, not `Json`: rustc would print `locksley::js::Json` beside
    `locksley::Json`.
17. **T** `$x ? json(&a) : json(&b)` and `json(&a) : null` are accepted, `null : json(&a)` is not: the
    result has the first branch's kind, and as `Any` the JSON could be assigned to a signal. The
    error names the order.
18. **T** The formatter breaks a backend action with options that does not fit, also those of today:
    a line for the route and each option, and for each field of an object that still does not fit.
19. Accepted: a `//` comment before an object's `{` expands the object; the formatter's one-line
    check of a statement does not count its `;`.
20. Accepted: a hand-written `Serialize` that imitates `serde_json`'s private `RawValue` can put code
    into `json(..)`, as it can in a `script` today. ARCHITECTURE.md will say so.
21. Checked in Chromium and Firefox with the pinned bundle and attributes rendered by Locksley:
    payload, headers, `?? null`, repeat counts and `requestCancellation` do what 3.4 says, and every
    name in the list of forbidden headers is dropped. Not checked: hidden tabs (`openWhenHidden`).

`@query`

22. **T** `query` is reserved: an app function `@query(..)` needs another name. `@query` need not
    state what it sends, unlike `@get`: the data goes into the body, not the URL.

Signal list

23. **T** `signals = [$a, $(expr)]` (Q14), without an `exclude` form (Q15).
24. **T** A listed local signal is sent; `_` names inside a listed object are not (Q16).
25. **T** An empty list means `none`: the review found an error for it would reject only a spelling.
26. Accepted: a signal listed twice is not reported; it changes nothing.
27. **T** The formatter breaks a list that does not fit into one signal per line.
28. Checked in Chromium and Firefox with the pinned bundle: exactly the listed signals are sent, with
    nested, local and similar names (`n`, `n2`); `@query` sends the method QUERY with a JSON body.
Final reviews

29. **T** A list given to any other option is an error that names that option. The final review found
    that `form = [$q]` dropped the list silently.
30. **T** `User-Agent` is an error too: Firefox sends it, Chromium drops it silently (checked in both).
31. **T** `null` behind `&&` or `||` is found like one in `? :`; `2s` and `500ms` get the hint that
    times are milliseconds.
32. Accepted: `X-HTTP-Method-Override: TRACE` and the like are dropped by the browser for their value,
    which a check of names cannot see. The help for an array inside `headers` talks about payloads.
33. The last review ran 539 combinations of option and value: none is dropped, changed or added to
    silently.
