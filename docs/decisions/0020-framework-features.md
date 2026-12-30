# 0020. One feature per web framework, `axum` first

Status: accepted (2026-12-30)

## Context

Axum support had two features: `axum` (`Html` is a response) and `typed-routing` (every
axum-extra `TypedPath` is a `js::Route`), which implied `datastar`. Other frameworks had
nothing, and no book page said what an app on one of them does.

## Decision

- **A framework feature is named after the framework and covers everything Locksley does for
  it.** `axum` makes `Html` a response and, with `datastar`, every `TypedPath` a `Route`.
  `typed-routing` is removed without an alias: Cargo cannot deprecate a feature, so an
  alias would warn nobody.
- **A framework feature does not imply `datastar`.** That would check the `data-*` names of
  every app that returns `Html` from a handler. `Route` lives in `locksley::js`, so a
  `TypedPath` is a `Route` when both features are on.
- **`axum` is the only framework feature for now.** `actix-web` comes next, then others such
  as Rocket (#109). Each one costs a clippy run, a test, an example app and a dependency
  tree of about 100 crates, and saves an app one line per response (on Rocket also
  a wrapper for its URL type). The actix-web that resolves on Rust 1.88 has open advisories
  and the fixed one needs 1.89, so its feature raises the MSRV ([0014](0014-msrv.md)) for
  every user of Locksley.
- **The book shows how to use any other router** (`how-to/routes.md`): `Route` by hand, and
  the framework's own HTML response type. Its lines for actix-web and Rocket are not
  doctests, because they would bring those dependency trees into every test build.
- Rejected: a separate feature for the response without axum-extra. It would bring the split
  back.

## Consequences

- An app with typed routes enables two features, `axum` and `datastar`. With both on, its own
  `impl Route` for a `TypedPath` type conflicts with Locksley's and has to go.
- `axum` alone depends on axum and axum-extra: 38 crates, where the response needs 19. An
  axum app has most of them; a library that wants only the response pays.
- axum-extra has breaking releases more often than axum. An app on another version than
  Locksley's gets no `Route` for its `TypedPath`s; the book's features table names the
  version.
- With `axum` and `strict-values` but without `datastar`, URL attributes take only literals
  (#112).
- Locksley does not reject a route whose text segment is `.`, `..` or empty; the book warns
  about it (#111).
