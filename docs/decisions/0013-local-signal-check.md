# 0013. Unused local signals are reported through a helper constant

Status: accepted (2026-12-24)

## Context

0007 makes an unused signal a `dead_code` warning: `derive(Signals)` generates one
constant per field, and `js!` refers to it. A local signal (a field whose name starts
with `_`, which Datastar never sends to the server) gets the constant `signal::_name`,
and rustc does not report unused items whose names start with `_`. So an unused local
signal passed `clippy -D warnings`. An attribute (`#[signals(local)] name`, rendered
as `_name`) was considered and dropped: `Display` and serde would write different keys
unless the adopter added a rename by hand, and templates would no longer show that a
signal is local.

## Decision

- For each field whose name starts with `_`, the derive generates a private helper
  holding the signal name, spanned at the field, and the constant reads it:

  ```rust
  /// The name of `$_menu_x`: unused when the signal is.
  const local_signal_menu_x: &::core::primitive::str = "_menu_x";
  pub(crate) const _menu_x: Signal<Num> = Signal::new(local_signal_menu_x);
  ```

  An unused `_menu_x` is reported as "constant `local_signal_menu_x` is never used" at
  the field. The helper's name names the signal, so the message does not send a reader
  looking for an unrelated item.
- The helper's name is `local_signal_` plus the name without its first `_`. If another
  field's constant or an earlier helper has that name, `_` is appended until it is free
  (fields `_menu_x` and `local_signal_menu_x`: `local_signal_menu_x_`).
- The helper is a `&str`, not a `()` read with `let _ = helper;`, which clippy reports
  as `let_unit_value`. Its type is fully qualified, so a user type `str` reached through
  the module's `use super::*` cannot capture it. It has a doc line, for
  `missing_docs_in_private_items`.
- `#[signals(server)]` on a `_` field is a compile error: Datastar never sends a local
  signal, so the server cannot read it.
- Field names, `$_name` in templates, `Display`, serde and `#[signals(patch)]` are
  unchanged.

## Consequences

- This relies on observed rustc behaviour (1.99.1): the `_` rule of `dead_code` is a
  reporting filter, not a liveness root, so an item only a dead `_` item uses is
  reported. That is not a documented guarantee.
  `compile_fail_datastar/signals-unused-local.rs` holds it: a toolchain that changes it
  fails the suite.
- As for every signal, a `pub` struct's constants in a library are public API and never
  warn; a patch field naming `signal::_name` counts as a use.
- `#[signals(server)]` on a `_` field, which compiled in 0.0.2, is an error.
- The helper shadows a parent value named `local_signal_<rest>` that reaches the
  module through `use super::*`. Field types are types, so this only matters for a
  value used in a field type (an array length), which is contrived.
