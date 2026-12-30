# Framework features: `axum` with typed routes, and routes from any router

Status: decisions

Issue: #8. Decisions this builds on: [0002](../decisions/0002-strictness-rule.md),
[0011](../decisions/0011-value-checks.md) (URL attributes take a `Route` under
`strict-values`), [0014](../decisions/0014-msrv.md) (the MSRV is the lowest version that
compiles).

## Summary

- The feature `axum` covers everything Locksley does for axum: `Html` is a response, and
  every axum-extra `TypedPath` is a `locksley::js::Route` (when `datastar` is on, because
  `Route` exists only there).
- The feature `typed-routing` is removed (breaking).
- No feature for another framework in this change (Q1); others follow in #109.
- A new book page shows the two things an app on any framework needs: answer with the
  rendered template, and implement `Route` for the app's route types.

## 1. What exists

- `locksley/Cargo.toml`: `axum = [axum-core, http]`; `typed-routing = [datastar,
  axum-extra]`. Two comments there, the docs.rs features, the self dev-dependency and `book-tests/Cargo.toml` name
  `typed-routing`; so do the `justfile` (`locksley_features`, a comment), a comment in
  `deny.toml` and ARCHITECTURE.md ("Testing").
- `locksley/src/lib.rs`, `axum_support`: `IntoResponse for Html`. Test:
  `locksley/tests/axum.rs`.
- `locksley/src/js.rs`: `trait Route: Display`, and the blanket impl for `TypedPath` under
  `typed-routing`. Its doc and its `on_unimplemented` note name `typed-routing`; the note is
  pinned in `compile_fail_datastar/js-actions.stderr`.
- Tests with `TypedPath`: `tests/js.rs`, `attributes.rs`, `url_attributes.rs`,
  `pass_strict/url-route-reference.rs`. A `Route` without axum-extra: `Plain` in
  `tests/js.rs`.
- Book: `how-to/axum.md`, `reference/crates-and-features.md`, `reference/js.md`,
  `reference/strict-values.md`, `reference/syntax.md` (integrations not ported from Maud);
  the README lists the features. No page explains `Route` for its own sake.

## 2. Design

### The feature

```toml
axum = ["dep:axum-core", "dep:http", "dep:axum-extra"]
```

```rust
#[cfg(feature = "axum")]
#[diagnostic::do_not_recommend]
impl<T: axum_extra::routing::TypedPath> Route for T {}
```

The module `js` is compiled only with `datastar`, so the impl needs both features without a
second `cfg`. An app replaces `typed-routing` with `axum` and `datastar` in its manifest and
changes nothing else:

```toml
# before
locksley = { .., features = ["axum", "typed-routing"] }
# after
locksley = { .., features = ["axum", "datastar"] }
```

The note of the `Route` error becomes:

> implement `locksley::js::Route` for the route type (`Display` gives the path), or enable
> the feature `axum` for axum-extra's `TypedPath`

### The book page

`book/src/how-to/routes.md`, "Use routes from any router":

1. A route type is a type with `Display` and an empty `impl Route`. Example: an enum with a
   number and a text segment. A text segment must be percent-encoded, which `Display` does
   not do by itself; the example does it with the crate `percent-encoding` and asserts the
   output of a slug with a space and a `/`.
2. A router's own URL type (Rocket's `uri!`, actix-web's `url_for`) goes into a newtype,
   because the orphan rule forbids `impl Route` for a foreign type.
3. Answer with a template: `into_string()` in the framework's HTML type, as a table
   (actix-web `web::Html::new`, Rocket `content::RawHtml`), and the header
   `text/html; charset=utf-8` for others.

`how-to/axum.md` and the reference pages link it.

## 3. Where the rule lives

"What is a route" stays in `locksley/src/js.rs` (the trait and its one blanket impl). No
table or check changes; `strict-values` keeps using the same trait.

## 4. Tests

- The existing `TypedPath` tests, through the self dev-dependency's `axum` in place of
  `typed-routing`.
- `compile_fail_datastar/js-actions.stderr` re-blessed: only the note changes.
- `tests/axum.rs` runs without `--all-features` too, because the self dev-dependency enables
  `axum`.
- `just lint-features` builds `axum` without `datastar`; the runs with `--all-features` and
  the self dev-dependency build both.
- The new page is a doctest (`book-tests/src/lib.rs`, `SUMMARY.md`; `tests/sync.rs` compares
  them).

## 5. Docs

- With commit 2: `README.md` (feature list), `how-to/axum.md` (its manifest needs
  `["axum", "datastar"]` for the typed routes), `reference/crates-and-features.md` (the row
  `axum`, with the condition `datastar` and the axum-extra version; the row `typed-routing`
  goes), `reference/js.md`, `reference/strict-values.md`, ARCHITECTURE.md ("Testing").
- With commit 3: `how-to/routes.md`, `SUMMARY.md`, and links from `how-to/axum.md`,
  `reference/js.md` and `reference/syntax.md`.
- With the cleanup: a decision record "Framework features" (the next free number): one
  feature per framework, `axum` does not imply `datastar`, when a framework gets one.

## 6. Complexity (the questions of #48)

- Features: one fewer. `just lint` loses a clippy run; no test run is added.
- Second way to write something: removed (`typed-routing` next to `axum`).
- Dependencies: `percent-encoding` as a dev-dependency of the unpublished `book-tests`; it
  is in `Cargo.lock` already.
- Cost: `axum` alone brings axum-extra and with it axum, 38 crates in place of 19. An app
  that serves with axum has most of them; a library that only wants `IntoResponse` pays.

## 7. Commits

1. `docs(changes): plan for framework-features`.
2. `feat(locksley)!: typed routes with the feature axum`, with a `BREAKING CHANGE:` footer:
   the feature list, the manifest before and after, and that a hand-written `impl Route` for a
   `TypedPath` type now conflicts when `axum` and `datastar` are on. Done when no file but
   the changelog and this plan names the feature `typed-routing` of `locksley`
   (axum-extra's feature has the same name), the docs of section 5 say when a `TypedPath` is a
   `Route`, and `just check-all` passes.
3. `docs(book): use routes from any router`. Done when the page is a doctest and
   `just check-all` and `just book` pass.
4. `docs: decisions and docs for framework-features`: the decision record, ROADMAP step 4 done, this plan deleted.

## 8. Risks

- axum-extra raises its minor version more often than axum. An app on another minor version
  gets no `Route` impl for its `TypedPath`s and sees the `Route` error. This exists today;
  the features table names the version (0.12).

## 9. Questions

**Q1. Which frameworks beyond `axum` get a feature in this change?** Answer
(user, 2026-12-30): none; `actix-web` comes first later, then others such as Rocket (#109).

| Framework | What a feature would add | What the app writes without it | Cost |
|---|---|---|---|
| actix-web | `Responder for Html`; no typed route type to bridge (`url_for` takes a name and strings) | `web::Html::new(page)` | 102 crates in the tree; raises the MSRV to 1.89 (below) |
| Rocket | `Responder for Html`; `Route` for the `Origin` of `uri!` | `RawHtml(page.into_string())`; a newtype for `Origin` | 116 crates; on Rust 1.88 the resolver holds it at 0.5.1 |
| salvo | `Scribe for Html` | its HTML type or the header | 1.3.1 needs Rust 1.95 |
| warp, poem, submillisecond | the response trait | the framework's HTML type or the header | not measured |

- No known app uses Locksley with one of them; the one known web app uses axum with
  `TypedPath`.
- Each adds a feature, a clippy run, a test, an example app (#14) and a dependency whose
  breaking releases become Locksley's.
- actix-web does not fit the MSRV of 1.88. The resolver holds it at 4.17.0 with actix-http
  3.19.0, where `cargo deny` fails on seven advisories (RUSTSEC-2026-0446 to 0448, 0455, 0552
  to 0554). The fixed actix-http needs Rust 1.89. `foldhash` also needs the license Zlib in
  `deny.toml`. Rocket has no such problem: 0.5.1 has no advisory, and 0014 accepts versions
  that are held back.
- ROADMAP.md asks for one framework feature in 0.1; others come by demand, in the milestone
  `more frameworks`.

Alternative: `actix-web` as the second feature (the most used of them after axum). It would
be a commit of its own after commit 2, and it raises the MSRV to 1.89 for every user of
Locksley.

**Q2. How is `typed-routing` replaced?** A: removed. B: kept as a deprecated alias for
`axum` and `datastar`. Call: A. Cargo has no deprecation for features, so nobody would be
told; 0.0.x allows the break, and cargo's error names the missing feature.

**Q3. Does `axum` imply `datastar`?** A: yes, as `typed-routing` did. B: no, the impl exists
when both are on. Call: B. `datastar` checks every `data-*` name in the build, which an
axum app without Datastar must not get by returning `Html` from a handler.

**Q4. A separate feature for apps that want `IntoResponse` without axum-extra?** Call: no.
That is the split this change removes; an axum app has most of the crates already.

**Q5. Does `Route` move out of `js`, so that URL attributes take routes without
`datastar`?** With `axum` and `strict-values` but without `datastar`, `href=(typed_path)` is an
error, and URL attributes take literals only; `typed-routing` avoided this by implying
`datastar`. Call: no move. It is a second public change (a new path for the trait) for a
combination no known app has; `reference/strict-values.md` states the limit already, and the
row `axum` of the features table names the condition.

**Q6. Do the book's actix-web and Rocket lines become doctests?** Call: no. They would bring
over 100 crates each into every test build. The page names the types in a table and compiles
only the framework-neutral code.

## Decision log

Visible to an app or a template author:

1. Q1: `axum` only, the user's answer (2026-12-30). ROADMAP.md names the others, `actix-web`
   first, then others such as Rocket (#109). The book keeps the table with their one-line
   forms.
2. Q2: the feature `typed-routing` is removed, without an alias: a feature alias warns nobody,
   and 0.0.x allows the break.
3. Q3: `axum` does not imply `datastar`, which would turn on the `data-*` checks. A
   `TypedPath` is a `Route` when both are on.
4. Q4: no separate feature for `IntoResponse` alone, although `axum` alone grows from 19 to
   38 crates: it would bring back the split. The features table and the footer say so.
5. Q5: `Route` stays in `locksley::js`: moving it is a new path for a combination no known app
   has (`axum` and `strict-values` without `datastar`: literals only in URL attributes).
6. The note of the `Route` error names the feature `axum` in place of `typed-routing`.
7. The routes page says that a text segment must not be empty, `.` or `..`: browsers resolve
   `%2E%2E` too. It is advice in the book; Locksley does not check it when rendering.

Internal:

8. Q6: the actix-web and Rocket lines are a table, not doctests: over 100 crates each. Both
   reviewers compiled them against the real crates.
9. `percent-encoding` is a new dev-dependency of `book-tests`; it was in `Cargo.lock` already.
10. The self dev-dependency enables `axum`, so `tests/axum.rs` runs without `--all-features`
    too.

Accepted review nits:

11. The `Route` note does not name the axum-extra version: a second place to update. The
    features table has it.
12. The URL attribute's note under `strict-values` names `datastar` and not `axum`, as before.
