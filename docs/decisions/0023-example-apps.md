# 0023. One example app per framework feature

Status: accepted (2026-12-30)

## Context

The book teaches one thing at a time with short blocks. Nothing showed a whole app: a router, the
modules `class`, `id` and `signal`, a request that goes from an attribute to a handler, and
`locksley.toml`. `axum` is the only framework feature for now
([0020](0020-framework-features.md)).

## Decision

- **Each framework feature gets an app in `examples/<framework>/`**, a workspace member called
  `locksley-example-<framework>`, unpublished. The apps share no code: each is read alone. Rejected:
  a file in `locksley/examples/`, which has no manifest or `locksley.toml` to show and puts its
  dependencies into the library's; a workspace of its own, which needs a lockfile and a CI job.
- **CI keeps the apps true.** Their own tests send requests to the router and compare the rendered
  actions with their options, since the compiler checks the routes but not that the handler reads
  what the action sends. `cli/tests/examples.rs` runs `locksley check -D warnings` and
  `locksley fmt --check` in each.
- **The examples do not count for the MSRV** ([0014](0014-msrv.md)): the dependencies of a web
  server must not decide what the published crates require.
- **An app has no known defects.** People copy an example, and a defect that its README excuses
  says that one cannot build a smooth app of several pages with Datastar. What an app leaves out is
  out of scope by nature: a database, accounts. The bookshop on axum:
  - reports a failed request. In Datastar 1.0.5 a network error with `retry = never` sends no
    event of its own, only `finished`; so a request that finishes without an answer in the page has
    failed, whatever the reason. Datastar has no timeout, so five seconds without an event give a
    message too;
  - marks buttons `aria-disabled` while a request runs, and guards the action with the same signal.
    `disabled` would drop the keyboard focus. When an answer removes the focused button, the focus
    moves to the region, and "Remove" ignores the second click of a double click, which would hit
    the next line;
  - runs one request at a time, the refresh below included: several `data-indicator`s share one
    signal, and each of them clears it. The server is safe against a repeated order as well:
    Chromium and Firefox send a POST again by themselves when a connection breaks;
  - sends each write as a form with `method` and `action`, which Datastar takes over. Without
    JavaScript the handler redirects. That is why it uses `@post(.., form)` and no PUT or DELETE,
    which a form cannot send;
  - leaves the check of the fields to the browser (`required`, `pattern`), which also moves the
    focus. The server refuses what the page cannot send;
  - forbids the cache to store pages, and asks for the cart again when the browser shows a page
    that it kept in memory.
- **Handlers answer Datastar with `Html`.** Datastar patches the elements of a `text/html` answer
  with status 200 by their ids. The SDK and event streams are for signals and several updates.
- **Datastar comes from the CDN with a hash**, because an example is what people copy. The app has
  functions for `js!`, so its one script imports Datastar through an import map, and the hash
  stands in the map's `integrity`; a tag of its own for Datastar would not guarantee the order.
  The repository still holds no Datastar code, and tests need no network.
- **The `class` module is written by hand.** A build script that generates it would be half of the
  app; the how-to is linked.
- **The book links to the app** and does not include its code.

What it costs ([0019](0019-complexity.md)), each a copy of a fact:

- The import map's URL and hash repeat Datastar's release. The app's test compares them with
  `locksley::datastar::VERSION` and with `datastar.facts`, where `just datastar-extract` writes the
  hash. Where `.datastar/` is present, a test of `locksley-syntax` compares the facts with its
  bundle; it needs the dev-dependencies `sha2` and `base64`.
- The `class` constants repeat names of the stylesheet. A test looks up every rendered class.
- `app.js` lists its functions once more to register them. A test compares the list with the
  exports. No test runs a browser: what the functions do is checked by hand.

## Consequences

- An app compiles with and without `strict-values`, because the runs with `--all-features` turn it
  on for the whole build. It cannot turn it on itself: Cargo would unify the feature into the runs
  that test the permissive default.
- A Datastar bump also changes the import map of each app (CONTRIBUTING.md, "Bumping Datastar").
- An advisory in a dependency that only an example has fails `just deny`.
