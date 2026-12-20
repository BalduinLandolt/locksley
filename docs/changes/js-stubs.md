# `js_stubs!` replaces `locksley-build`

Status: decisions

Issue: #38

Decisions this plan builds on: [0007](../decisions/0007-js-scope.md) (`js!` is small;
larger logic goes to a JS function, called as `@name(..)`),
[0002](../decisions/0002-strictness-rule.md) (strict about names it can check). It
supersedes [0008](../decisions/0008-js-functions-from-files.md) (stubs generated in
`build.rs` by `locksley-build` on oxc).

## Summary

- An app declares the stubs of its JS functions in Rust, with a macro: one
  `js_stubs!` per JS file, one `fn` line per function (name, argument kinds, return
  kind).
- Each stub is checked against the file's text at compile time: an
  `export function name(..)` with that many arguments must exist. A renamed or removed
  function, or a changed argument count, is a compile error at the stub.
- The check is a text scan, best effort. There is no JS parser, no build script and no
  JSDoc: the kinds are what the Rust line says.
- `locksley-build`, its fixture crate and the oxc dependency go away.
- Calls do not change: `js!{ @menuLeft($menu_x) }` still expands to
  `action::menuLeft(..)`, with rustc's errors for a wrong name, arity or kind, and
  `dead_code` for a stub nothing calls. A stub written by hand stays valid.

## 1. What exists

- `locksley::js::{Call, CallArg, Arg}` (`locksley/src/js.rs`): `Call::new(name, args)`
  builds `@name(args)`; `Arg<K>` bounds an argument's kind. `js!` expands `@name(..)`
  to `action::name(..)` (`macros/src/js_gen.rs`, `JsCallArgs::Function`). This is the
  stub contract and stays as it is.
- `locksley-build` (`build/`, about 1,460 lines): `analyze.rs` (accepted export forms,
  the entry-module check, on oxc), `jsdoc.rs` (JSDoc kinds), `lib.rs` (the stub text,
  rustfmt-clean). Tests: `build/tests/fixtures/` (13 fixture directories) and
  `build/fixture-crate/` (an app crate with a `build.rs`, a render test, one pass case
  and four trybuild cases: unknown function, wrong arity, wrong kind, unused export).
- Stubs written by hand in the generated shape: `locksley/tests/js.rs`,
  `locksley/tests/compile_fail_datastar/js-actions.rs`, `book-tests/tests/sync.rs`, and
  hidden lines of the book's doctests.
- `book-tests/tests/build.rs` compiles the book's `build.rs` example against
  `locksley-build` (a dependency in `book-tests/Cargo.toml`) and puts every `js` block
  of the book through oxc; the block marked `// wrong` must fail.
- Datastar's action names in `js!`: `BACKEND_ACTIONS` and `OTHER_DATASTAR_ACTIONS`
  (`peek`, `setAll`, `toggleAll`) in `syntax/src/js.rs`. `clipboard`, `fit` and `intl`
  are reserved only by `build/src/analyze.rs`.
- References to the crate outside `build/`: `Cargo.toml` (two members),
  `release-plz.toml`, `.github/workflows/ci.yml` (license loop, `cargo package`
  exclude), `deny.toml` (an exception for `dragonbox_ecma`, via oxc, and a comment on
  the unpublished fixture), `justfile` (`bless`), `scripts/check-comments.sh` (a skip
  path and its header comment), `locksley/src/js.rs` (`Call`'s doc), `AGENTS.md`,
  `ARCHITECTURE.md`, `CONTRIBUTING.md`, decision 0007 (cites 0008), the book (`introduction.md`, `tutorial/js-function.md`,
  `how-to/js-actions.md`, `reference/js.md`, `reference/crates-and-features.md`,
  `explanation/why-locksley.md`, `explanation/datastar-with-locksley.md`), decision
  0008, `ROADMAP.md` ("the build step" in the security review).
- `locksley-build` 0.0.1 is published on crates.io (a name holder, like the other
  crates). The open release PR (#36, v0.0.2) includes it.

A survey of the app Locksley came from: 18 exported functions in three files (271 lines
of JS), 13 with no argument, 5 with one, changed in 2 of 93 commits. Its stub module in
the new form is 18 lines.

## 2. The design

### The macro

Feature `datastar`, exported as `locksley::js_stubs!`:

```rust
mod action {
    locksley::js_stubs! {
        "../static/js/actions/menu.js":
        /// The left edge of the menu, kept in the viewport.
        fn menuLeft(x: Num) -> Str;
        fn anchorLeft() -> Num;
    }
    locksley::js_stubs! {
        "../static/js/actions/page.js":
        fn focusId(id: Str);
    }
}
```

- The path is a string literal, resolved like `include_str!`: relative to the file that
  holds the macro call (Q1).
- A stub line is `fn name(arg: Kind, ..) -> Kind;`. Argument kinds are `Bool`, `Num`,
  `Str` or `Any`; the return kind is one of those or `Stmts`. Without `->` the function
  returns statements (Q3).
- Doc comments on a line become the stub's docs.
- The name is the JS function's name, written as it is in JS. It is a Rust identifier
  (so ASCII letters, digits and `_`, no keyword) and not one of the Datastar actions
  `js!` knows: `get`, `post`, `put`, `patch`, `delete`, `peek`, `setAll`, `toggleAll`
  (the two lists in `syntax/src/js.rs`, unchanged). `clipboard`, `fit` and `intl` are no
  longer reserved: `js!` treats them as app functions today, and that does not change.

### The expansion

Per stub line, in the shape `locksley-build` writes today:

```rust
const _: () = {
    let found = ::locksley::js::export_arity(
        include_str!("../static/js/actions/menu.js"),
        "menuLeft",
    );
    assert!(found.is_some(), "<message 1>");
    assert!(matches!(found, Some(1)), "<message 2>");
};
/// The left edge of the menu, kept in the viewport.
#[allow(non_snake_case, reason = "the JS function's name")]
#[allow(clippy::too_many_arguments, reason = "one per JS argument")]
pub(crate) fn menuLeft(
    x: impl ::locksley::js::Arg<::locksley::js::Num>,
) -> ::locksley::js::Call<::locksley::js::Str> {
    ::locksley::js::Call::new("menuLeft", [x.into_arg()])
}
```

- One `const` item per stub, spanned at the stub's name, so every wrong stub gives its
  own error at its own line. The messages are literals the macro builds (a `const`
  panic cannot format). The file is scanned once per stub, not once per assertion
  (section 7, `const` evaluation cost).
- The stubs are `pub(crate)`, like the constants of `ids!`.
- The macro reads no files. `include_str!` does, so rustc tracks the JS file and
  rebuilds when it changes, and a missing file is rustc's error.

### The scan

One hidden `const fn` in the runtime, `locksley::js::export_arity(source, name) ->
Option<usize>` (the name is the implementer's choice). It is the only place the rule
lives:

- An export is `export function` at the start of a line (only whitespace before it),
  whitespace, the name, optional whitespace, `(`. So `export async function`,
  `export function*`, `export const name = ..` and `export { name }` are not found, and
  `menuLeftover` does not match `menuLeft`.
- The arguments are the parameters after the first one, Datastar's context. Parameters
  are split at top-level commas, with `( )`, `[ ]` and `{ }` nesting (a destructured
  context, a default value with a call). A trailing comma counts nothing. A function
  with no parameter at all has zero arguments; 0008 required the context parameter,
  and a text scan has no reason to (JavaScript ignores the extra argument).
- A UTF-8 byte order mark at the start of the file is skipped.
- The first match wins.

What the scan does not understand, and the book says so: comments and strings. An
export inside a block comment or a template literal is found; a comma or bracket inside
a string in a default value is counted. Nothing checks the kinds against the JS, the
syntax of the file, a second export of the same name, or that the function is
registered with Datastar.

### Errors

| Mistake | Error |
|---|---|
| no such export | ``js_stubs!: no `export function menuLeft(..)` at the start of a line in "../static/js/actions/menu.js"; an action is a plain function declaration, not `async`, not a generator, not `export const` `` |
| wrong argument count | ``js_stubs!: `menuLeft` in "../static/js/actions/menu.js" does not take 1 argument after the context parameter`` |
| missing file | rustc's ``couldn't read `..` `` at the macro call |
| unknown kind | ``js_stubs!: `Number` is not a kind; an argument is `Bool`, `Num`, `Str` or `Any` `` (the return kind message adds `Stmts`) |
| a Datastar action's name | ``js_stubs!: `post` is one of Datastar's own actions (`get`, `post`, `put`, `patch`, `delete`, `peek`, `setAll`, `toggleAll`); rename the JS function`` |
| a Rust keyword as the name | ``js_stubs!: `type` is a Rust keyword, so `js!` cannot call it as `@type(..)`; rename the JS function`` |
| not a stub line | ``js_stubs!: expected `fn name(arg: Kind, ..) -> Kind;` `` |
| two stubs of one name | rustc's "the name `menuLeft` is defined multiple times" |
| a call's name, arity, kind; an unused stub | unchanged (rustc, `Arg`'s `on_unimplemented`, `dead_code`) |

### What goes away

- The crate `locksley-build`, `build/fixture-crate/`, the oxc pins and the
  `dragonbox_ecma` exception in `deny.toml`.
- JSDoc kinds, the build-time JS syntax check, the rules on export forms beyond what the
  scan needs, the duplicate-export error, the generated doc line with file and line.
- The entry-module check (`.entry("static/js/app.js")`): nothing checks that `app.js`
  imports each action file (Q2). The failure is Datastar's `UndefinedAction` in the
  console on the first call.
- An export without a stub is not noticed. (An unused stub still is.) 0008 named
  noticing unused functions as a goal; that now holds for declared stubs only.
- The oxc check of the book's `js` blocks. The blocks stay as files that the book's
  tests scan, but nothing parses them as JavaScript.

## 3. Where each rule lives

- The stub line's grammar and the kind names: the macro's input parser, in
  `locksley-macros` (`macros/src/stubs.rs`). No tool reads `js_stubs!`, so it does not
  go to `locksley-syntax`.
- Datastar's action names: `BACKEND_ACTIONS` and `OTHER_DATASTAR_ACTIONS` in
  `locksley_syntax::js`, used as they are. The macro's message lists them from there.
- What counts as an export and how arguments are counted: the runtime `const fn` only.
- The stub's shape (`Call::new`, `Arg<K>`): `macros/src/stubs.rs` only, since
  `build/src/lib.rs` is gone. ARCHITECTURE.md's invariant "the stub `locksley-build`
  writes must match what `js!` expands `@name(..)` to" becomes the same sentence about
  `js_stubs!`.

## 4. Tests

- **The scan**: a table test in `locksley/tests/js_stubs.rs` (or beside the function),
  one case per rule above and per documented blind spot (so a later change of the scan
  shows up), also with `\r\n` line endings. Each case is evaluated at run time and at
  least the main ones in a `const`.
- **JS fixtures**: `locksley/tests/js_actions/menu.js`, `press.js`, `many.js`, taken
  from `build/fixture-crate/js/actions/`.
- **Render** (`locksley/tests/js_stubs.rs`): the fixture crate's `row()` view with
  `js_stubs!` stubs, rendered text as in `build/fixture-crate/tests/render.rs`,
  including the eight-argument function (clippy must stay quiet under `just lint`).
- **trybuild, `compile_fail_datastar/`**: `js-stubs-missing-export.rs` (a misspelt
  name, an `async` export, an export only in a line comment), `js-stubs-arity.rs`,
  `js-stubs-missing-file.rs`, `js-stubs-syntax.rs` (unknown kind, a Datastar action's
  name, a Rust keyword as the name, not a stub line, no path), `js-stubs-duplicate.rs`, and the four fixture-crate
  cases moved over (`unknown-function`, `wrong-arity`, `wrong-kind`, `unused-export`
  with `#![deny(dead_code)]`).
- **trybuild, `pass_datastar/`**: `js-stubs-all-called.rs`.
- `locksley/tests/js.rs`, `compile_fail_datastar/js-actions.rs` and
  `book-tests/tests/sync.rs` keep their hand-written stubs: that form stays supported.
  Their doc line changes to "in the shape `js_stubs!` expands to".
- **Book** (`book-tests/`): `tests/build.rs` and the `locksley-build` dependency go.
  The chapters' `js_stubs!` blocks are real doctests: a chapter is included from
  `book-tests/src/lib.rs`, so a relative path resolves against `book-tests/src/`, and
  the chapters' JS files live in `book-tests/static/js/actions/`. A sync test compares
  each `js` block of the book with its file, and a test asserts that the scan does not
  find the block marked `// wrong` (an arrow function in a constant).

## 5. Docs

- Book: `how-to/js-actions.md` rewritten ("Declare JS actions with `js_stubs!`", the
  file name stays so links hold): the action files, the entry module, the macro, the
  errors, the blind spots, what belongs in a JS function. `tutorial/js-function.md`:
  the "Generate the stubs" section becomes the macro. `reference/js.md` ("App
  functions"), `reference/crates-and-features.md` (the crate row and the two sentences),
  `introduction.md`, `explanation/why-locksley.md` (the stubs are declared, not
  generated; "the macro reads no files" still holds),
  `explanation/datastar-with-locksley.md` and `SUMMARY.md` (the link text).
- A new decision record with the next free number (0012 unless another change takes
  it first); 0008 gets `Status: superseded by` it, and 0007 cites the new one.
- `Call`'s API doc in `locksley/src/js.rs`.
- ARCHITECTURE.md (bird's-eye view, crates, code map, the two invariants, testing),
  AGENTS.md (crate list, dependency line, snapshots, the oxc rule), CONTRIBUTING.md,
  ROADMAP.md (security review: "the build step").
- Repository: `Cargo.toml`, `Cargo.lock`, `release-plz.toml` (also its "all six crates"
  comment), `ci.yml`, `deny.toml`, `justfile`, `scripts/check-comments.sh`, `book-tests/Cargo.toml`.
- `CHANGELOG.md` is written by release-plz and not touched.
- Issues, after the PR is open: #23 (an `Id` kind for JS action parameters) reworded
  from JSDoc to a kind in a stub line; #11 (MSRV policy) loses its oxc constraint; #16
  (security review) loses the build step and the oxc pin.

## 6. Sub-steps and commits

Each builds and passes `just check-all`.

1. `feat(locksley): js_stubs! declares checked JS action stubs`
   The scan, the macro, the tests of section 4 except the book. `locksley-build` still
   exists. Done when the new tests pass and the fixture crate's cases have their copies
   under `locksley/tests/`.
2. `feat!: remove locksley-build in favour of js_stubs!`
   Deletes `build/`, the workspace members and every repository reference; rewrites the
   book chapters and `book-tests` (they cannot build without the crate otherwise);
   updates ARCHITECTURE.md, AGENTS.md, CONTRIBUTING.md and ROADMAP.md, so no commit
   documents a command that no longer exists. Done when `grep -ri "locksley.build\|oxc"`
   finds only decisions 0007 and 0008, this plan and `CHANGELOG.md`, and
   `cargo deny check` has no unused exception.
3. `docs: decision record for js_stubs!` (the cleanup phase)
   The new decision record, 0008 superseded, 0007's citation; deletes this plan.

Out of scope: converting the app that uses `locksley-build` today (its own repository,
after this is merged), and bumping `rust-version` now that oxc no longer holds it (#11).

## 7. Risks

- **A text scan is fooled.** Accepted: the blind spots are listed, tested and in the
  book. The cost of a miss is a runtime error the old design caught at build time.
- **Paths relative to the source file** are long from a nested module
  (`"../../../static/js/actions/menu.js"`). trybuild compiles its cases in place, so
  they resolve their fixtures the same way.
- **`const` evaluation cost.** Each stub scans its file in the compiler's interpreter,
  in the app's build. A throwaway scanner with two scans per stub measured, on a 100 KB
  file, about half a second per stub and 11 seconds for 20 stubs; near 300 KB rustc's
  `long_running_const_eval` lint (deny by default) stopped the build. So: one scan per
  stub, a scan that stops at the first match, and the implementer measures again and
  the book states the limit as a rule (action files are small; a bundle is not an
  action file).
- **trybuild output of a missing file** contains the OS error text; CI runs on Linux
  only, which pins it.
- **The open release PR (#36)** would publish `locksley-build` 0.0.2 if merged before
  this change. release-plz rewrites it after the merge.
- **crates.io** keeps `locksley-build` 0.0.1 whatever the repository does (Q4).

## 8. Questions

**Q1. How is the JS file's path resolved?**
(a) Like `include_str!`, relative to the file with the macro call. (b) Relative to the
crate root (`CARGO_MANIFEST_DIR`).
Recommendation: (a). It is the rule Rust users know, the macro stays a thin wrapper, and
trybuild cases work (their manifest directory is a generated one). The price is longer
paths in nested modules.

**Q2. The entry-module check (`app.js` imports every action file)?**
(a) Drop it. (b) A second scan: `js_stubs!` takes an optional entry path and checks for
an `import` of the file's name.
Recommendation: (a). The failure is loud (Datastar's `UndefinedAction` on the first
call), and how an app registers its actions is not Locksley's to prescribe.

**Q3. A stub line without `->`?**
(a) Returns statements (`Call<Stmts>`), like a JS function without a `return` value.
(b) The return kind is always written.
Recommendation: (a). It reads like Rust's unit return, and an action that only acts
(focus, a gesture's bookkeeping) needs no kind.

**Q4. `locksley-build` 0.0.1 on crates.io?**
(a) Yank it after this is merged: it stays listed as yanked and the name stays yours.
(b) Delete it: crates.io allows that within 72 hours of publishing; the name becomes
free for anyone. (c) Leave it.
Recommendation: (a). Nobody depends on a name holder, and keeping the name prevents a
stranger from publishing a `locksley-build` later. Either way it is a `cargo yank` (or a
click on crates.io) with your token; the agents do not run it.

## 9. Decisions (user, 2026-12-20)

The user accepted every recommendation ("go"):

- Q1: the path resolves like `include_str!`, relative to the file with the macro call.
- Q2: the entry-module check is dropped.
- Q3: a stub line without `->` returns statements.
- Q4: `locksley-build` 0.0.1 is yanked on crates.io after the merge, by the user.
- Implementation starts from the docs branch, not after the docs PR merged.

## Decision log

Items marked **[T]** change what a template author sees (a message, an accepted or
rejected stub line, a documented rule).

Commit 1 (`feat(locksley): js_stubs! declares checked JS action stubs`):

1. The scan is `locksley::js::export_arity(source, name) -> Option<usize>`, hidden, on
   byte slices: the only copy of the rule.
2. **[T]** Whitespace in the scan is ASCII space, tab, VT and FF; line breaks also count
   inside the parameter list; a line ends at `\n` only. An unclosed parameter list ends
   at the end of the file.
3. **[T]** Comments (`//`, `/* */`) inside the parameter list are skipped, unlike the
   plan's "comments are not understood": Prettier puts a comment after a trailing comma,
   which otherwise counted as one more argument (review round 2). Comments elsewhere and
   strings stay blind spots.
4. The whitespace pattern is written twice in `locksley/src/js.rs` (inline in
   `export_arity` for speed, in `skip_space`; with line breaks in `count_arguments`),
   with a keep-in-sync comment: a call per line is slow in the `const` interpreter.
5. Macro errors are `syn::Error`s with the plan's messages; the Datastar names are
   listed from `BACKEND_ACTIONS` and `OTHER_DATASTAR_ACTIONS`, the kinds from one
   constant.
6. **[T]** Messages the plan did not have: the return kind message (adds `Stmts`); "expected
   the JS file's path, a string literal followed by `:`, before the stubs"; a non-ASCII
   name ("is not an ASCII name"; `Call::new` would panic on it at run time); "only doc
   comments go on a stub line" for any other attribute (review round 1: an author tries
   `#[expect(dead_code)]`); "`_` is not a name `js!` can call" (round 2).
7. **[T]** `gen` gets the keyword error (reserved in edition 2024, unknown to `syn`;
   review round 1). A raw name `r#name` is the JS name `name`; `r#type` still gets the
   keyword error (round 1 nit: `r#menuLeft` was reported as a keyword).
8. **[T]** Lines are split at top-level `;`: each wrong line gets its own error and valid
   lines are still emitted. A line that ends early, an empty line and a doc comment
   without a line are reported at their `;` or last token, not at the whole call
   (review round 2).
9. Spans: the stub `fn` at its name (otherwise rustc reports no `dead_code` for macro
   output of another crate), parameters at their kind, `include_str!` at the path (a
   missing file is one error at the path).
10. Fixtures: `unusual.js` (an `async` export, a commented-out export) is new; `many.js`
    loses its JSDoc, which only tested JSDoc handling.
11. The `js_stubs` API doc example is `ignore`, with an app's path: the published
    package holds only `src/`, so a runnable doctest on a test fixture would fail from
    the package. The book's examples compile the same form.
12. Measured: 100 KB file with 20 stubs at its end builds in 1.38 s (0.04 s with
    hand-written stubs), about 70 ms per stub per 100 KB; `long_running_const_eval`
    fires between 1.9 MB and 2.5 MB for one stub (implementer and final reviewer).
13. Rejected: a keyword as an argument name (`fn f(type: Num)`) keeps the generic line
    error at `type`; the argument names are Rust-only, so the author renames them freely.
14. Rejected: the arity error naming the count found; a `const` panic cannot format, so
    it needs one literal per possible count, and the plan's message points at the line.
15. Accepted: with `clippy::nursery` each stub gets `redundant_pub_crate`; the stubs are
    `pub(crate)` like `ids!`'s constants, and lint attributes go on the module.

Commit 2 (`feat!: remove locksley-build in favour of js_stubs!`):

16. The chapters' JS files live in `book/src/static/js/actions/`, not
    `book-tests/static/` as the plan said: rustdoc resolves `include_str!` in a chapter's
    doctest against the chapter's own path, so `"../static/js/actions/menu.js"` (what an
    app writes from `src/main.rs`) resolves there for both chapters. mdBook publishes
    the two files with the book; harmless.
17. `book-tests/tests/js.rs` replaces `tests/build.rs`: each action file block equals
    its file, the chapter's `app.js` block imports each action file the chapter shows,
    and the scan finds no name in a `// wrong` block. `app.js` is not a file.
18. **[T]** The how-to is "Declare JS actions with `js_stubs!`" (same file name, so links
    hold). It states the size rule ("Action files are small ... a bundle is not an action
    file", about 70 ms per stub per 100 KB, rustc stops near 2 MB) and lists the blind
    spots: comments and strings, regex literals, rest parameters, default exports, an
    export broken over lines or with a comment between its words, line ends other than
    `\n`/`\r\n`, non-ASCII whitespace; each has a case in `BLIND_SPOTS` (final review; the orchestrator's
    call: document these, handle only comments in the parameter list).
19. **[T]** The book's error table quotes the messages with the book's name `menuLeft`;
    not every quote is verbatim in a `.stderr` (those use other names), and no sync test
    reads this table. Accepted: the sync tests cover "Coming from Maud" only.
20. `reference/js.md`: a hand-written stub "works the same way, unchecked", no longer
    "the shape the generator writes" (it uses `pub fn` and a module-level allow).
21. `deny.toml`: the `Apache-2.0 WITH LLVM-exception` license (only `dragonbox_ecma`)
    goes; `[licenses.private] ignore` stays, its comment now naming
    `locksley-book-tests`.
22. The trailer of commit 2 reads "Claude Fable 5.2" (from the spawn prompt); the
    orchestrator asked to correct it to the session's model during the cleanup rebase.
