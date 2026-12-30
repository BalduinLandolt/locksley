# 0006. Datastar is known to the macro

Status: accepted (2026-12-19, values revised 2026-12-20, version policy
2026-12-24, event keys and nonce 2026-12-29, filters 2026-12-30; recorded 2026-12-20, when the repository was
created)

## Context

Maud cannot take an attribute name from a Rust value, so Datastar attributes
(`data-on:click__debounce.300ms`) are written by hand and their values are strings of
JavaScript. A typo in a name or modifier silently does nothing; a value built from a
user string runs as code.

## Decision

- Feature `datastar`: every `data-*` name is checked against one Datastar version per
  Locksley release (1.0.5 today): plugin, key rules (required, forbidden, form),
  modifiers and their tags. Names are unquoted and lowercase; modifiers need no quotes.
  Unknown `data-*` names are errors. Non-Datastar data attributes are written quoted
  (`"data-theme"=(..)`), which is also the escape hatch for Datastar names Locksley
  does not know (Pro attributes, own plugins, a newer Datastar). One part of a name can be
  quoted on its own: the property of `data-bind`'s `__prop` (0011).
- A `data-on:` key for which the table has an attribute `data-on-<key>` (`interval`,
  `intersect`, `signal-patch`, `signal-patch-filter`) is an error: no DOM event of that name
  fires. An app that dispatches one quotes the attribute name. Other event names are not
  checked, because custom events are legitimate. `data-nonce` is an error on any element
  but `html`, the only one Datastar reads it from.
- The table lives only in `locksley_syntax::datastar` (`DATASTAR`). A test compares it
  with facts extracted from the Datastar release bundle (`just datastar-extract`).
- Values are typed: each attribute has a value kind with a trait (`StatementValue`,
  `ConditionValue`, `TextValue`, `AttrValue`, `AriaValue`, `FilterValue`, `Expression`,
  `SignalName`, `Signals`). Values are `js!{ .. }` (0007) or `(expr)`/`[option]` of a type
  implementing the trait. String literals do not compile (except on
  `data-preserve-attr`). The first six are sealed: only `js!` values implement them.
  `Expression` stays an app-implementable escape hatch only for
  the keyless object forms. `data-json-signals` and `data-on-signal-patch-filter` take a filter
  ([0024](0024-signal-filters.md)).
- `data-attr:aria-*` states with a `Bool` value render `String(..)` automatically.
- Version policy: one Datastar version per Locksley release, exposed as
  `locksley::datastar::VERSION`; several versions at once are not supported. Apps vendor
  exactly that bundle and compare it with `VERSION` in a test. A bump that changes the
  attribute table (a name, key, value or modifier that compiled is rejected, or the
  reverse) is a breaking release: a minor version from 0.1.0 until 1.0, while in 0.0.x every
  release may break and the changelog marks it. One that leaves the table unchanged is a
  patch release; the app's test then fails until it vendors the new bundle, as intended.
- htmx is a later, second feature built the same way.

## Consequences

- A Datastar bump is new extracted facts, the table's version (and its rows where they
  differ) and a Locksley release. Apps keep their vendored Datastar at Locksley's version.
- The `datastar` feature turns on `locksley-macros/datastar`; `locksley-syntax` has no
  features, tools choose the rules with `CheckOptions::datastar`.
- Datastar values never come from runtime strings, except through the documented escape
  hatches (quoted names, `Expression`, `SignalName`, `Html::from_already_escaped`).
