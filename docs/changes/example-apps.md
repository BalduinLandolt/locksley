# An example app per framework feature

Status: cleanup

Issue: #14. Builds on [0002](../decisions/0002-strictness-rule.md),
[0014](../decisions/0014-msrv.md), [0019](../decisions/0019-complexity.md),
[0020](../decisions/0020-framework-features.md) (`axum` is the only framework feature for now)
and [0021](../decisions/0021-cli-check.md).

## Summary

- `examples/axum/` is a small bookshop: a list of books, a page per book, a cart that Datastar
  updates, an order form. `cargo run -p locksley-example-axum` serves it.
- It shows the parts together that the book shows one by one: typed routes, `ids!`, a `class`
  module, `derive(Signals)`, `js!` with the backend actions' options, `locksley.toml`.
- CI builds and tests it, and runs `locksley check -D warnings` and `locksley fmt --check` on it.
- The book and the README link to it.
- The book's axum how-to says that a handler can answer a Datastar request with `Html`.
- No published code changes.

## 1. What exists

- `book/src/how-to/axum.md`: a handler that returns `Html`, typed routes in `js!`, and "A
  Datastar request expects `text/event-stream`", which is not the whole truth: Datastar 1.0.5
  also takes a `text/html` answer and patches its top-level elements by their ids
  (`.datastar/library/src/plugins/actions/fetch.ts`, `dispatchNonSSE`). It reads the body only of
  a 200.
- `book-tests/` runs the book's Rust blocks. No place in the repository has a whole app: no
  `main`, no `locksley.toml`, no request that goes from an attribute to a handler.
- `cli/tests/` runs the `locksley` binary in temporary directories, never on a real crate.
- Workspace members that are not published are named in `just doc` and in CI's `cargo package`.

## 2. The app

`examples/axum/`, package `locksley-example-axum`, `publish = false`, one binary:

| File | Holds |
|---|---|
| `Cargo.toml` | stands alone except for the `path` of `locksley`: `locksley` with `axum` and `datastar`, axum, axum-extra, serde, tokio |
| `locksley.toml` | `datastar = true` |
| `src/main.rs` | `main`, the routes, the state, the handlers |
| `src/views.rs` | the `class`, `id` and `signal` modules, the signal struct, the templates |
| `src/style.css` | the stylesheet, in the page's `style` with `Trusted(include_str!(..))` |
| `src/tests.rs` | requests to the router without a socket |
| `README.md` | how to run it, where to look for what, what a real app does differently |

Routes, each a `TypedPath`:

| Route | Methods | Used in |
|---|---|---|
| `Home`, `/` | GET | `href` |
| `BookPage { id }`, `/books/{id}` | GET | `href` |
| `CartLine { id }`, `/cart/{id}` | PUT, DELETE | `@put(CartLine { id }, signals = [$quantity])`, `@delete(CartLine { id }, signals = none)` |
| `Order`, `/order` | POST | `@post(Order, form, retry = never)` |

- Every page holds the cart, `section #cart`, with the order form inside it. The three writes
  answer with that region, which Datastar morphs by its id. No SDK and no event stream.
- `@put` sets a quantity, so Datastar's repeat after a network error does no harm. An order must
  not run twice, hence `retry = never`. The options are there because the app needs them.
- `ShopSignals { quantity: u32, _busy: bool }` derives `Signals` and `Deserialize`; the handler
  takes it as axum's `Json`. `_busy` has `#[serde(skip_deserializing)]`, as the lint
  `local_signal_deserialized` asks. The `body` declares the signals.
- The quantity is a `select` from 1 to 5. A number field would send 0 when it is empty, and 1.5
  would get a 422 that the visitor never sees, because Datastar ignores the body of every status
  but 200.
- `_busy` is the `data-indicator` of the button and of the order form, and disables both, so a
  double click orders once. The name has no `required`: in 1.0.5 an indicator stays true after a
  failed validation (js.md).
- A blank name gives the region again with a message at the field, with status 200. An empty cart
  has no order form; an order that arrives all the same answers with the empty cart.
- One cart for all visitors, in memory. Sessions would be about axum, not Locksley. The README
  says so.

## 3. Datastar's script

A `script type="module"` with the jsDelivr URL of the release, as Datastar's guide has it. The
repository holds no Datastar code (CONTRIBUTING.md, "Bumping Datastar"), and a browser is the only
one that loads it: tests need no network. A test compares the version in the URL with
`locksley::datastar::VERSION`. The README says that a real app serves its own copy.

## 4. Where it runs

- **Workspace member.** `just lint`, `just test` and `cargo deny` cover it without a line of their
  own. `just doc`, CI's `cargo package` and the MSRV job exclude `locksley-example-*`, a pattern,
  so the next framework's app needs no edit there.
- **Not in the MSRV job.** The MSRV is a promise about the published crates, and an example's web
  server must not raise it. 0014 and CONTRIBUTING.md get the longer command.
- **With and without `strict-values`.** The runs with `--all-features` turn the feature on for the
  whole build, so the app compiles both ways. It cannot turn it on itself: Cargo would unify it
  into the runs that test the permissive default.
- **A later framework** gets `examples/<framework>/`, the package `locksley-example-<framework>`
  and a line in the workspace members. The apps share no code: each is read alone.

## 5. Tests

- `examples/axum/src/tests.rs`, through `tower::ServiceExt::oneshot`:
  - the pages are 200 and HTML, an unknown book is 404;
  - the script's version is `locksley::datastar::VERSION`;
  - each class that the pages render is in `style.css`;
  - each page has the cart region;
  - PUT with the JSON that Datastar sends answers with the cart region and the book in it,
    DELETE removes it, a quantity out of range is 422;
  - an order with a blank name gives the message and keeps the cart, one with a name empties
    it, one with an empty cart answers with the empty cart.
- `cli/tests/examples.rs`: for each directory in `examples/`, `locksley check -D warnings` and
  `locksley fmt --check` succeed there, with the directory's `locksley.toml`. It fails if there is
  no directory.
- By hand, once, in Chromium and Firefox: add a book, remove it, order with a blank name, order,
  double click on the order button, with the real bundle.

## 6. Docs

- `book/src/how-to/axum.md`: links the app; "Answer with Datastar events" says first that `Html`
  is an answer too, patched by the ids of its top-level elements. `README.md` links the app.
- ARCHITECTURE.md (crates, testing), AGENTS.md (crates, `cargo run`), ROADMAP.md.
- Decision record `0023-example-apps.md`; 0014 and CONTRIBUTING.md on the MSRV command;
  `deny.toml`'s comment on the unpublished crates.

## 7. Commits

1. `docs(changes): plan for example-apps`
2. `docs(examples): a bookshop on axum`: the crate, `Cargo.lock`, `just doc`, CI's package and
   MSRV jobs, `deny.toml`, `cli/tests/examples.rs`. Done when `just check-all` passes and the app works in both browsers.
3. `docs(book): answer a Datastar request with Html`: the how-to, both links. Done when the
   doctests and `just book` pass.
4. `docs: decisions and docs for example-apps`.

## 8. Complexity

- 4 (a copy of a fact): the URL of Datastar's script repeats the pinned version. A test compares
  them. The other option, a route type that writes the URL from `VERSION`, hides a plain URL.
- 4 again: the constants of the `class` module repeat names of `style.css`, by hand. A test looks up
  every rendered class in the stylesheet, rustc reports a constant that no template uses. A build
  script that generates them would be half of the app; the how-to is linked.
- The other facts the app shares with the book are Locksley's own rules: the compiler,
  `locksley check` and the tests notice a difference.

No to the others: no syntax, feature, setting or type of Locksley's changes.

## 9. Risks

- CI builds hyper, tokio's network part and their dependencies, in the check and test jobs. The
  cache holds them.
- An advisory in a dependency that only the app has fails `just deny` for every PR, as one in a
  dev-dependency already does.

## 10. Questions

- **Q1. Where does it live?** (a) `locksley/examples/axum.rs`, (b) a workspace member in
  `examples/`, (c) a workspace of its own. Call: b. In (a) there is no `Cargo.toml` and no
  `locksley.toml` to show, and its dependencies become the library's dev-dependencies; (c) needs
  its own lockfile and CI job.
- **Q2. Does the book include its code?** (a) link, (b) mdBook `include`. Call: a. The how-tos
  teach one thing with a short block; the app is read as a whole.
- **Q3. How is Datastar loaded?** (a) CDN, (b) a copy in the repository, (c) fetched by a recipe.
  Call: a. (b) breaks the rule that the repository holds no Datastar code; (c) makes
  `cargo run` fail without a step before it.
- **Q4. An `integrity` hash on the script?** Call: no. It would be a second fact to change with
  each bump, and nothing without a network would notice a wrong one.
- **Q5. Datastar's Rust SDK for the answers?** Call: no. `Html` with status 200 does it, and that
  is what the feature `axum` gives. The how-to keeps the SDK for signals and streams.
- **Q6. A JS function with `js_stubs!`?** Call: no. The tutorial covers it, and the bookshop has
  no need for one.
- **Q7. Generate the `class` module?** Call: no, by hand with a link to the how-to (section 8).
- **Q8. Is the app in the MSRV job?** Call: no (section 4).

## Decision log

Numbered; (visible) marks what a reader of the book or the app sees.

Complexity:

1. Question 4: the script's URL and hash repeat Datastar's release. A test compares them with `VERSION`
   and `datastar.facts`;
   CONTRIBUTING.md's steps for a bump name the URL.
2. Question 4: the `class` constants repeat `style.css`. A test looks up every class of the pages
   and answers.

The app:

3. (visible) Q1: a workspace member, `examples/axum/`, unpublished: a complete crate to read,
   covered by the existing jobs.
4. (visible) Q3: Datastar comes from the CDN: no Datastar code in the repository, no network in
   the tests. Q4 (vetoed, 2026-12-30): the script has `integrity` and `crossorigin`, because an
   example is what people copy. `just datastar-extract` writes the hash into `datastar.facts`. The
   app's test compares the page with it, also in CI; a test of `locksley-syntax` compares the facts
   with `.datastar/bundles/` where that is present. New dev-dependencies there: `sha2`, `base64`.
5. (visible) Q5: handlers answer with `Html`, no SDK.
6. (visible) Q6, Q7: no `js_stubs!`, the `class` module by hand.
7. Put, remove and order share `_busy`: while one runs, all are disabled, or a late answer could
   replace the confirmation of an order.
8. (visible) The app does not report failed requests, and a disabled button loses the keyboard
   focus. The README names both among what a real app does differently: neither is about Locksley.
9. A test compares the whole actions, options included: the compiler checks the routes, not that
   the handler reads what the action sends.
10. Q8: the MSRV job excludes the examples: a web server's dependencies must not decide the MSRV of
    the published crates. The app does compile on 1.88 today.

The book:

11. (visible) Q2: the how-to and the README link to the app; its code is not included.
12. (visible) The how-to's section "Answer with Datastar events" becomes "Answer a Datastar
    request" and starts with `Html`. "A Datastar request expects `text/event-stream`" was wrong.

CONTRIBUTING.md's steps for a Datastar bump are reordered, so that each test can pass at its step.
Reviews of the plan, the commits, the branch and the hash: no criticals, no finding rejected.
