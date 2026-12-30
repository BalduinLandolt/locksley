# Filters for `data-json-signals` and `data-on-signal-patch-filter`

Status: decisions

Issue: #17. Builds on [0002](../decisions/0002-strictness-rule.md),
[0006](../decisions/0006-datastar-in-the-macro.md), [0007](../decisions/0007-js-scope.md),
[0019](../decisions/0019-complexity.md) and [0022](../decisions/0022-backend-action-options.md).

## Summary

- Both attributes take a filter written in `js!`: `include = ..`, `exclude = ..` or both.
- A filter names signals as `signals = [$a, $b]` of the backend actions does, or gives a regular
  expression as a string.
- They no longer take an app's `Expression` (breaking).

```rust
// before
pre data-json-signals=(MyFilter) {}          // an app type that writes `{include: /^q$/}`
// after
pre data-json-signals=js!{ include = [$q, $page] } {}
div data-on-signal-patch=js!{ @saveDraft() }
    data-on-signal-patch-filter=js!{ exclude = [$elapsed] } {}
pre data-json-signals=js!{ include = [$user], exclude = r"\.password$" } {}
```

## What exists

What Datastar 1.0.5 does (`.datastar/library/src/`: `plugins/attributes/jsonSignals.ts`,
`onSignalPatch.ts`, `utils/text.ts`, `engine/signals.ts`), run in Chromium and Firefox with the
same result:

- `jsStrToObject` reads the value with `JSON.parse`, and evaluates it as JavaScript only when that
  fails. There are no signals in it: `$x` is a `ReferenceError`. JSON needs no evaluation, so it
  also works under a CSP without `unsafe-eval` and without `data-nonce`; `{include: /q/}` does not.
- The object has `include` and `exclude`, each a string or a `RegExp`. Other names are ignored.
  The defaults are everything and nothing: unlike the backend actions, local signals are in.
- A string becomes `RegExp(s.replace(/^\/|\/$/g, ""))`. So `"/^q$/i"` is the pattern `^q$/i`,
  which matches nothing, without an error. An unanchored `"q"` also matches `subq`. An empty
  string matches everything. A malformed pattern is a `SyntaxError` in the console: at once for
  `data-json-signals`, on each patch for the other.
- The patterns are tested against the path of each value (`user.name`). An array is one value for
  `data-json-signals` (`items`), but a patch of one element has the path `items.0`.
- A computed signal that changes sends no patch, so a filter for one never lets anything through.
- `on-signal-patch` reads the filter once, when `data-on-signal-patch` itself is applied. A morph
  that adds, changes or removes only the filter has no effect.

In Locksley both rows of `DATASTAR` (`syntax/src/datastar.rs`) have the kind `Expression`.
`JsSignalList`, `signal_list` (`syntax/src/js.rs`) and `js::signal_name`, `Send::Signals`
(`locksley/src/js.rs`) are the signal list of 0022.

## Design

### Syntax

A `js!` block may be one filter: `include = part`, `exclude = part`, or both in any order,
separated by `,`. A part is

- a list of signals `[$name, $(expr)]`: these signals, with everything inside them;
- a string literal or a Rust value that is a string (`PATTERN`, `(format!(..))`): a JavaScript
  regular expression, tested against the path of each value. The bound is `PatternValue`, not
  `ToJs`: a `Js<Str>` can hold a signal (`js!{ $q.trim() }`), which does not exist there.

`include =` can start nothing else in `js!`, where only signals are assigned; `include == $q`, with a
Rust value `include`, stays a comparison. The AST gets `JsStmt::Filter(JsFilter)`. A filter is the
whole block, so no other rule meets it. Its kind is `js::Filter`, which only the new value trait
`FilterValue` takes (not `Any`: a JS function can return `null`, on which Datastar throws). A filter
built in Rust (`let f = js!{ include = [$q] };`) can be spliced or given as an option.

`JsMode::Filter` is the mode of the two attributes: a filter, or one Rust value. Codegen writes
`error::<Filter>()` there for whatever the check reports, so that message stays the only one.

### Rendering

JSON, with the names in the order `include`, `exclude`:
`{"include": "^(q|page)(\\.|$)"}`. The pattern of a list is the one `Send::Signals` writes,
from one function.

### Errors

From the check (`js::filter`, whose result codegen uses as well, as `backend_options`):

- `` `include` is given twice ``
- `` `include` takes a list of signals or a regular expression `` for `include = $q`, `#id`, `1`
- `` a regular expression in a filter is written without slashes and flags `` for a literal such as
  `"/^q$/"` or `"/^q$/i"`; `"/api/v"` and `"src/"` are text
- `` `data-json-signals` takes one filter `` for any other `js!` block there
- `` `data-text` takes a value, not a filter ``
- `` a filter is not a statement in `js!` `` for a filter next to other statements, in an `if`, or in
  an attribute that runs code

From the parser: `` expected `include = ..` or `exclude = ..` after `,` ``, a missing `,`, a regular
expression without quotes, Datastar's object `{ include: .. }`, and helps for filters on a list with something else in it
(`[$user.name]`, `["q"]`) and on a misspelled first name (`includes = [$q]`).

From rustc: `` `data-json-signals` and `data-on-signal-patch-filter` take a filter, not `..` ``, with a
note that shows `` js!{ include = [$name] } ``.

The placeholder of the kind in helps (missing value, string literal, `=$name`) is
`js!{ include = [$name] }`.

## Where each rule lives

- Which attribute takes a filter: `ValueKind::Filter` in the `DATASTAR` table.
- What a filter may say: `js::filter` in `syntax/src/js.rs`.
- The text: `js::filter` and `signals_pattern` in `locksley/src/js.rs`.
- Layout: `fmt/src/layout.rs`: one line if it fits, else one part per line.

## Tests

- trybuild: `compile_fail_datastar/js-filters.rs` (each check and parser error, wrong attribute),
  `js-filter-types.rs` (an `Expression`, a `js!` value, a pattern that is one), `datastar-value-sealed.rs`.
- A pattern that is a `Js<Str>`, and `include == $q`, which stays a comparison.
- Render: `locksley/tests/js.rs` and `datastar.rs`: list, pattern, both, `$(expr)`, option, Rust
  values with quotes, `;` and markup.
- `syntax/tests/`: table kinds, check cases; `extract_facts` asserts that the bundle turns a
  filter's string into a `RegExp` as described.
- Formatter: `fmt/tests/rules.rs` and a corpus case. `generated-tests`: `templates.rs` (syntax),
  `json.rs` (a hostile pattern in an attribute).

## Docs

Book: `reference/js.md` (section "Filters": also array paths, computed signals, patterns that match
too much, and that a filter is read once), `reference/datastar.md` (value table, escape
hatches). `ARCHITECTURE.md` (code map). Decision record 0023; 0006, 0007 and 0022 get a pointer.

## Commits

1. `feat(js)!: filters for data-json-signals and signal patches`: all code and tests, with a
   `BREAKING CHANGE:` footer. Done when `just check-all` and `just test-generated` pass and a
   page rendered by Locksley behaves as described in both browsers.
2. `feat(syntax): a lint for a signal patch filter on its own`: a registry entry, the rule beside
   `data_show`, tests. Then `feat(syntax): a lint for a filter that lets nothing through`. Done when `just check-all` passes.
3. `docs: decisions and docs for filter-values`: the docs above, deletes this plan.

## Complexity

- Question 1 (a form that looks like an existing one): `include = [$q]` next to
  `signals = [$q]`. The names are Datastar's, and `signals` has no opposite on purpose (0022), while a
  filter needs `exclude`. One difference: `signals = [$user]` leaves out names in `$user` that
  start with `_`, because it sends them; a filter only shows or watches, and keeps them.
- Question 2 (rejects a template that would render correctly): the error on slashes also hits a
  path with a slash at both ends, `"/files/"`, and `r"/api/\d+/v"`. A lint would not reach the usual case, `"/^q$/i"`,
  before the filter silently shows or watches the wrong signals; `("/files/")` is a Rust string and works.
- Question 4 (a copy of a fact): `filter_pattern` relies on Datastar removing a `/` at each end of a
  string; `extract_facts` notices when a release stops. The lint `signal_patch_filter_alone` names its two attributes, as
  `polling` names `on-interval`; nothing notices when a release renames them.
- Question 5 (a trait for one property): `PatternValue`, public like the other traits of the
  kinds, keeps out a `Js<Str>`, which may hold a signal, with an error that says so.
- Question 6 (an escape hatch without a template that needs it): the pattern. It is the only way
  to name a value inside an object signal, and the pinned release takes it. A heuristic: which
  strings are JavaScript literals with flags (entry 11).
- Question 7 (something new to know): an app with an `Expression` for these attributes rewrites it.

## Risks

- `include` or `exclude` as a Rust value followed by `=`: was an error before, so nothing breaks.
- A match on `JsStmt` in the lint module: small conflict with the parallel lint work.

## Questions

- **Q1. Form:** (a) `js!{ include = [$q] }`, (b) the object of 0022, `js!{ { include: [$q] } }`,
  (c) a Rust type, `(SignalFilter::new().include(&signal::q))`. Call: (a). (c) needs no grammar, but
  is a second way to name signals in a template (`signal::q` for `$q`), and the list, its parser,
  its layout and its pattern exist since 0022. (b) doubles the braces, and the object would have to
  take lists that a payload must reject.
- **Q2. Patterns:** none, literals only, or any string. Call: any string. Fields of an object
  signal and names from data cannot be listed. A pattern is JSON, so it stays data.
- **Q3. Keep `Expression` as a second type for these attributes?** Call: no. A filter says all that
  Datastar reads except the flags of a `RegExp`, and `[Qq]` replaces the one that matters, `i`.
- **Q4. An unanchored pattern that looks like a name, `include = "q"`:** Call: allowed, explained in the
  book. `exclude = "password"` is a sensible pattern (0002: permissive about values).
- **Q5. Which patterns to reject:** only a literal written as in JavaScript, `"/^q$/"` or
  `"/^q$/i"`, not `"/api/v"`. Any other `/` is text. An empty list or pattern does in the browser
  what it says (0019, question 2); a lint, `empty_signal_filter`, reports the two that let
  nothing through. In a Rust value nothing is checked; the book says so.
- **Q6. `data-on-signal-patch-filter` without `data-on-signal-patch`** does nothing. Call: the lint
  `signal_patch_filter_alone`, at `warn` (orchestrator).

## Decision log

"(visible)" marks what a template author sees. All but 11 and 12 are owner calls.

Complexity ([0019](../decisions/0019-complexity.md)):

1. **(visible)** Question 1: `include = [$user]` looks like `signals = [$user]` of an action, but keeps
   the names inside `$user` that start with `_`: an action sends them, a filter only shows or watches.
2. **(visible)** Question 2: the error on `"/^q$/"` also hits a path with a slash at both ends,
   `"/files/"`, and a pattern for one that ends in flag letters, `r"/api/\d+/v"`. The usual mistake,
   `"/^q$/i"`, would silently match nothing; a string in parentheses, `("/files/")`, works.
3. Question 4: the runtime relies on Datastar removing a `/` at each end of a string; `extract_facts`
   notices when a release stops.
4. Question 5: the trait `PatternValue` keeps out a `Js<Str>`, which may hold a signal, with an error
   that says so.
5. **(visible)** Question 6: regular expressions, the way out. Only they can name a value inside an
   object signal, and the pinned release takes them.
6. **(visible)** Question 7: an app with an `Expression` for these attributes rewrites it.

Plan:

7. **(visible)** Q1: `js!{ include = [$q], exclude = [$page] }`, with the signal list of 0022. Not a Rust
   filter type (a second way to name signals), not an object (double braces, and it would have to
   take lists that a payload rejects).
8. **(visible)** Q2: a part is a list or a regular expression, as a literal or a Rust string.
9. **(visible)** Q3: the two attributes take no `Expression` any more (breaking).
10. **(visible)** Q4: `include = "q"`, which also matches `subq`, is allowed; the book explains it.
11. **(visible)** Q5, after the user's veto of `"[/]api/v"`: a literal is an error only when it has the
    shape of a JavaScript literal, `"/^q$/"` or `"/^q$/i"`. `v` is also a flag, so `"/api/v"` has that
    shape too; with letters at the end it is an error only if a character between the slashes is
    special in a pattern (`\ ^ $ . * + ? ( ) [ ] { } |`). This is a guess (question 6 of 0019):
    `"/q/i"` is text and matches no `q`.
12. **(visible)** Q6: `data-on-signal-patch-filter` without `data-on-signal-patch` on the same element does
    nothing. Orchestrator's call: a lint in this change, `signal_patch_filter_alone`. Owner call: it
    warns by default, because the template renders and a handler can be added in a way
    that the check does not see (`data-attr=(..)`, a script).

Commit 1:

13. **(visible)** A `/` in a pattern that compiles is always text: the runtime writes `(?:)` next to one at an end,
    which Datastar would remove. `r"^files\.src/"` would otherwise match `files.srcSecret`.
    Run in Chromium and Firefox with the pinned bundle: a `/` at the start, at the end, at both.
14. **(visible)** Renders as JSON, `{"include": "^(q)(\\.|$)"}`, which Datastar reads without evaluating
    it. An empty list is `(?!)`, Datastar's own pattern for nothing.
15. **(visible)** Errors of their own for `include = /q/`, `{ include: .. }` and `includes = [$q]`: the first
    two are how Datastar's documentation writes a filter.
16. **(visible)** A filter may end in `,` or `;`: each has one possible meaning.
17. **(visible)** The label of "a `..` is not a value" names the kind instead of "statements here", since a
    filter gets the error as well.
18. The formatter puts a filter that does not fit on one line on one line per part.
19. `ValueKind::js_mode` replaces two copies of the mapping from a kind to its `js!` mode.

Accepted from the reviews:

20. `Signal::<Filter>::new(..)` and a hand-written `Call<Filter>` can stand for a filter; nobody writes
    those types by accident, and `Data` has the same shape.
21. A filter in an `if` in a value attribute gives two errors, as a value there does.
22. `include: [$q]` and quoted JSON get the general errors of `js!`.
23. A literal in parentheses, `include = ("/^q$/i")`, is a Rust value and not checked.

After the user's review:

24. **(visible)** Owner call: `include = []` and `exclude = ""` let nothing through, which is easily read as "no
    restriction". They compile (0019, question 2); the lint `empty_signal_filter` warns. `exclude = []`
    and `include = ""` change nothing and are not reported.
