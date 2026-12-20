# Crates and features

## Crates

| Package | Holds |
|---|---|
| `locksley` | the runtime: `Html`, `ToHtml`, `Id`, `IdRef`, `IdRefList`, escaping, axum, Datastar value traits, `js` (`Js<K>`, kinds, signals); re-exports the macros |
| `locksley-macros` | `html!`, `html_lazy!`, `ids!`, `id!`, `js!`, `derive(Signals)`: proc macros and code generation |
| `locksley-syntax` | the parser with recovery, AST, diagnostics, lossless printer, `check`, the Datastar table, the `js!` grammar |
| `locksley-fmt` | the formatter library |
| `locksley-cli` | the `locksley` binary: `fmt` (`check`, `list` and `migrate` are not implemented yet) |
| `locksley-build` | the build-script library: Rust stubs for the app's JS action files (on `oxc`) |

An app depends on `locksley` (and on `locksley-build` as a build dependency if it uses JS
actions). Dependencies point one way: `locksley-cli` uses `locksley-fmt`, `locksley-fmt`
and `locksley-macros` use `locksley-syntax`, and `locksley` uses only `locksley-macros`.
`locksley-build` stands alone; its stubs call the runtime's `locksley::js::Call`.

## Features of `locksley`

| Feature | Effect |
|---|---|
| `axum` | `Html` implements `IntoResponse` (`text/html; charset=utf-8`) |
| `datastar` | Datastar 1.0.5 attributes: checked names and typed values (`locksley::datastar`), `js!` and `derive(Signals)` (`locksley::js`) |
| `typed-routing` | implies `datastar`; every axum-extra `TypedPath` is a `locksley::js::Route` |
| `maud` | a bridge to Maud 0.28 (below) |
| `strict-values` | value checks that need types, for applications only ([The `strict-values` feature](strict-values.md)) |

None is on by default. Cargo unifies features: a feature that any crate in a build
enables is on for every crate in that build. That is why `strict-values` is for
applications only, and why `datastar` checks every `data-*` name in the build once one
crate enables it.

## The `maud` bridge

With the feature `maud`, `locksley::ToHtml` is implemented for `maud::Html`,
`maud::ToHtml` for `locksley::Html`, and `From` converts both ways. An app moving from
Maud view by view splices either side with `(x)`. Ids and classes are checked only on
the Locksley side, so convert whole views rather than single elements.
