# Unused local signals are reported

Status: decisions

Issue: #50. Builds on [0007](../decisions/0007-js-scope.md) ("unused signals are
`dead_code`").

## Summary

- A local signal (a `derive(Signals)` field whose name starts with `_`, which Datastar
  never sends to the server) that no `js!` uses is reported by `dead_code`, as every
  other signal is: "constant `local_signal_menu_x` is never used", pointing at the
  field `_menu_x`.
- Nothing else changes: no new attribute, fields keep their `_` names, templates write
  `$_menu_x`, `Display` and serde use the field name, `#[signals(patch)]` is unchanged.
- `#[signals(server)]` on a `_` field becomes an error: Datastar never sends it, so the
  server cannot read it.

## 1. What exists

- `macros/src/signals.rs`, `module()`: one constant per field,
  `const <field>: Signal<K> = Signal::new("<field>")`, spanned at the field's name, with
  `#[allow(dead_code)]` for `#[signals(server)]`. `patch_checks()` refers to
  `signal::<field>` in a `const _: () = { .. }`.
- rustc does not report unused items whose names start with `_`, so `signal::_menu_x`
  unused passes `clippy -D warnings`. It still computes their liveness: an item with an
  ordinary name that only the `_` item uses is reported when the `_` item is dead.
- Tests: `locksley/tests/compile_fail_datastar/signals-unused.rs` (unused ordinary
  signal), `pass_datastar/signals-server.rs`, `locksley/tests/js.rs` (`_local`, used
  through `js!` and a `signal` module with `pub(crate) use super::page_signals::*`;
  clippy lints it in `just lint`), unit tests `expansion`, `patch_expansion` in
  `signals.rs`.

## 2. Design

For each field whose name starts with `_`, `module()` generates a private helper
holding the signal name, spanned at the field's name, and the constant reads it:

```rust
/// The name of `$_menu_x`: unused when the signal is.
const local_signal_menu_x: &::core::primitive::str = "_menu_x";
/// `$_menu_x`
pub(crate) const _menu_x: Signal<Num> = Signal::new(local_signal_menu_x);
```

- The helper is a `&str`, not `()` with `let _ = helper;` (clippy's `let_unit_value`).
- Name: `local_signal_` plus the name without its first `_`, so the message names the
  signal. If another field's constant or an earlier helper has that name (fields
  `_menu_x` and `local_signal_menu_x`), `_` is appended until it is free.
- The helper has a one-line doc (`missing_docs_in_private_items`).
- `#[signals(server)]` on a `_` field: an error at the field,

  ```text
  error: `#[signals(server)]` on a local signal: Datastar never sends `_menu_x` to the server
         help: remove `#[signals(server)]`, or the leading `_` if the server reads it
  ```
- Patch structs: unchanged; a patch field naming `signal::_x` uses the constant, as for
  any signal.

The error, for `_menu_x` unused with `#![deny(dead_code)]`:

```text
error: constant `local_signal_menu_x` is never used
  --> src/page.rs:12:16
   |
12 |     pub(crate) _menu_x: i64,
   |                ^^^^^^^
```

## 3. Where the rule lives

`local_helpers()` and `module()` in `macros/src/signals.rs`; no other copy.

## 4. Tests

- `compile_fail_datastar/signals-unused-local.rs`: `_pop` used in `js!`, `_menu_x`
  unused, `signal` module re-export; `.stderr` has exactly the helper of `_menu_x`.
  This pins the rustc behaviour: a toolchain where it changes fails the suite.
- `pass_datastar/signals-local.rs` (`#![deny(dead_code)]`): `_pop`, `menu_x`,
  `_menu_x`, `local_signal_menu_x` used only in `js!` (no patch, which would keep them
  live by itself).
- `pass_datastar/signals-local-patch.rs`: a patch struct with `_` fields compiles and
  renders.
- `compile_fail_datastar/signals-server-local.rs`: the `server` error.
- Unit tests in `signals.rs`: the helper's expansion and the collision suffix
  (`local_signal_helpers`), the `server` error (`errors`).
- Clippy: `locksley/tests/js.rs`'s `_local` (used through `js!` and the re-export) is
  linted by `just lint`.

## 5. Docs (cleanup commit)

- `book/src/how-to/signals.md`: a sentence that unused `_` fields are reported, with
  the helper's name.
- `book/src/reference/coming-from-maud.md`: the "signal that no `js!` uses" row names
  the new case.
- ARCHITECTURE.md: the `signals.rs` code map line.
- Decision record `0013-local-signal-check.md`: the helper, and that it relies on
  observed rustc behaviour (the `_` rule is a reporting filter, not a liveness root),
  not a documented guarantee; `signals-unused-local.rs` holds it.

## 6. Commits

1. `docs(changes): plan for local-signal-check`.
2. `feat(macros): report unused local signals of derive(Signals)`: helper, unit tests,
   the four trybuild cases of section 4. Done when `just check-all` passes.
3. `docs: decisions and docs for local-signal-check` (cleanup).

## 7. Risks

- A rustc release starts treating `_` items as live roots: the trybuild case fails;
  fall back to another mechanism then.
- An adopter with an unused local signal and `-D warnings` gets a new error on
  upgrade. That is the point of the change; the downstream app has none.

## 8. Questions

- Q1: helper name. Options: `local_signal_<rest>`; a nested module
  `local_signal::<rest>`. Call: `local_signal_<rest>`, because rustc's message names
  only the item, and a nested module would also shadow a parent item `local_signal`
  in field types.
- Q2: collisions. Options: a compile error; a suffix. Call: append `_` until free; a
  struct with both names is legal and should compile.
- Q3: `#[signals(server)]` on a `_` field. Options: no helper; helper with
  `allow(dead_code)`; a compile error. Call (orchestrator): a compile error, because the
  server never receives a local signal, so the attribute's claim is false.

## Decision log

Marked [author] where a template author sees the result.

Commit `feat(macros): report unused local signals of derive(Signals)`:

1. [author] Q3: `#[signals(server)]` on a `_` field is a compile error ("Datastar never
   sends `_menu_x` to the server", help: remove `server` or the `_`). Orchestrator
   call: the server never receives a local signal. Behaviour change (it compiled
   before): the user may veto.
2. [author] Q1: the helper is `local_signal_<name without the _>`, so the message reads
   "constant `local_signal_menu_x` is never used" at the field. Owner call: rustc's
   message names only the item.
3. [author] Q2: on a collision with another field's constant or an earlier helper, `_`
   is appended until free (`local_signal_menu_x_`). Owner call: legal structs keep
   compiling.
4. [author] A `pub` struct's constants in a library never warn, `_` or not, as before;
   said in the book and the decision record, no code change.
5. The helper is a `&::core::primitive::str` holding the name, not `()` with
   `let _ = ..` (clippy's `let_unit_value`), and fully qualified so a user type `str`
   reached through `use super::*` cannot capture it.
6. The helper has a one-line doc (`missing_docs_in_private_items` would otherwise warn
   per field with no way to silence it); the unit tests pin the doc and the missing
   visibility.
7. Tests: the patch with `_` fields is its own pass case (`signals-local-patch.rs`),
   because a patch keeps the constants live by itself; unit test for a private struct
   and `module = ..`; the pass case's header states what it checks.
8. Accepted, decision record only: the helper shadows a parent value named
   `local_signal_<rest>` reaching the module through `use super::*` (contrived).
9. Rejected: none.
