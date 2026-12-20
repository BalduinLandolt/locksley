# 0006. Datastar is known to the macro

Status: accepted (2026-12-19, values revised 2026-12-20; recorded 2026-12-20,
when the repository was created)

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
  does not know (Pro attributes, own plugins, a newer Datastar).
- The table lives only in `locksley_syntax::datastar` (`DATASTAR`). A test compares it
  with facts extracted from the Datastar release bundle (`just datastar-extract`).
- Values are typed: each attribute has a value kind with a trait (`StatementValue`,
  `ConditionValue`, `TextValue`, `AttrValue`, `AriaValue`, `Expression`, `SignalName`,
  `Signals`). Values are `js!{ .. }` (0007) or `(expr)`/`[option]` of a type
  implementing the trait. String literals do not compile (except on
  `data-preserve-attr`). `Expression` stays an app-implementable escape hatch only for
  the keyless object forms, `data-json-signals` and `data-on-signal-patch-filter`.
- `data-attr:aria-*` states with a `Bool` value render `String(..)` automatically.
- htmx is a later, second feature built the same way.

## Consequences

- A Datastar bump is new extracted facts, a table change and a Locksley release. Apps
  keep their vendored Datastar at Locksley's version.
- The `datastar` feature turns on `locksley-macros/datastar`; `locksley-syntax` has no
  features, tools choose the rules with `CheckOptions::datastar`.
- Datastar values never come from runtime strings, except through the documented escape
  hatches (quoted names, `Expression`, `SignalName`, `Html::from_already_escaped`).
