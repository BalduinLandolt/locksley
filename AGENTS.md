# AGENTS.md

Notes for coding agents working on Locksley.

Locksley is an HTML template library for Rust: an `html!` macro derived from Maud 0.28,
with compile-time checks for classes, ids, id references, Datastar attributes and `js!`
expressions. Strict about names and syntax it can check, permissive about values;
projects opt into more strictness (lint levels, the `strict-values` feature).

## Crates

```
syntax/    locksley-syntax   parser with recovery, AST with trivia, lossless printer,
                             naming rule (names), check pass (check), Datastar table
                             (datastar), ids! input (ids), js! grammar and check (js),
                             URL scheme rule (url)
macros/    locksley-macros   html!, html_lazy!, ids!, id!, js!, js_stubs!,
                             derive(Signals): proc macros and code generation
locksley/  locksley          runtime: Html, ToHtml, Id, IdRef, IdRefList, Trusted,
                             json, escaping, axum, Datastar value traits, js (Js<K>, kinds, Signal,
                             the JS export scan of js_stubs!)
fmt/       locksley-fmt      formatter library
cli/       locksley-cli      the `locksley` binary (fmt, check and list; migrate later)
book-tests/                  locksley-book-tests (unpublished): the book's doctests
generated-tests/             locksley-generated-tests (unpublished): property tests
examples/                    example apps, one per framework feature (unpublished):
                             axum/ is locksley-example-axum
```

Dependencies point one way: `locksley-cli -> locksley-fmt -> locksley-syntax <-
locksley-macros <- locksley`.
Details and invariants: [ARCHITECTURE.md](ARCHITECTURE.md).

## Commands

Run inside the dev shell (`nix develop`) or with the toolchain of `rust-toolchain.toml`.

```sh
just check-all       # fmt-check, lint, test, doc, deny, check-comments: CI's check and test jobs
just test            # nextest without and with --all-features, then the doctests
just test-generated  # the property tests with more cases and a new seed (a minute)
just test-newest-deps  # the parser, formatter and CLI tests with updated dependencies (network)
just check-html-names  # the names of --strict-html against the current standards (network)
just lint            # clippy -D warnings: no features, all features, each feature
cargo run -p locksley-example-axum  # the example app on http://127.0.0.1:3000
just book            # build the book with llms.txt (needs mdbook, mdbook-llms)
just bless           # rewrite snapshots, the book's lints (LOCKSLEY_BLESS=1) and .stderr files
just check-comments  # TODO/FIXME, commented-out code, change-history words
just datastar-extract 1.0.5  # regenerate syntax/tests/data/datastar.facts (network)
just datastar-source # fetch the pinned Datastar release into .datastar/ (network)
```

- What Datastar does is read from the pinned release, never from memory or the website
  (which documents the latest release): `.datastar/library/src/` is the TypeScript
  source, `.datastar/bundles/` the built bundles. The directory is ignored by git; when
  it is missing, run `just datastar-source`.

- nextest does not run doctests. Doctests run as
  `cargo test --doc --workspace --exclude locksley-book-tests --all-features` and
  `cargo test --doc -p locksley-book-tests` (the README and the book show the permissive
  defaults, so they never run with `--all-features`), plus
  `cargo test --doc -p locksley-book-tests --features strict-values` for the
  `strict-values` chapter alone.
- `generated-tests/` checks syntax and value positions that its generators produce: extend
  `templates.rs` with new syntax, `output.rs` with a new value position. A failure's minimal
  input becomes an ordinary test ([CONTRIBUTING.md](CONTRIBUTING.md), "Generated tests").
- Snapshots: `LOCKSLEY_BLESS=1 cargo nextest run -p locksley-fmt` (formatter corpus).
  Review the diff before keeping it.
- trybuild `.stderr` files depend on the exact rustc: after a toolchain bump, regenerate
  with `TRYBUILD=overwrite` and review the diff.
- `strict-values` changes behaviour: test both ways (`just test` does). Tests that need
  strings in `#(..)` are `cfg(not(feature = "strict-values"))`.
- Browser behaviour that Locksley relies on is checked in both Chromium and Firefox (the dev
  shell has both; Chromium on Linux only). Have the page write its result into the DOM and
  `console.log` it: Chromium prints the DOM, Firefox the console. Firefox does not exit
  by itself, so `timeout` ends it (exit code 124):

  ```sh
  chromium --headless --virtual-time-budget=5000 --dump-dom "file://$PWD/page.html"
  p=$(mktemp -d); echo 'user_pref("devtools.console.stdout.content", true);' > "$p/user.js"
  timeout 15 firefox --headless --no-remote --profile "$p" "file://$PWD/page.html"
  ```

## Where things live

- [ARCHITECTURE.md](ARCHITECTURE.md): crates, code map ("where to change X"), invariants,
  testing.
- `book/`: the user documentation (mdBook, published to GitHub Pages with `llms.txt`).
  Its Rust blocks are doctests in `book-tests/`. The list in
  [Lints](book/src/reference/lints.md) is generated from the lint registry;
  [Checking](book/src/reference/checking.md) describes `locksley check`.
- `docs/decisions/`: decision records. Read the relevant one before changing a rule.
- `docs/changes/`: plans for work in progress, one file per change.
- [ROADMAP.md](ROADMAP.md): direction. Concrete work is in GitHub issues.
- [CONTRIBUTING.md](CONTRIBUTING.md): git workflow, Conventional Commits, PR shape.

## How Locksley differs from Maud

- Literal classes and ids (`.book-list`, `#page-title`) are checked constants from the
  `class` and `id` modules in scope; ids are declared with `locksley::ids!`.
- An element's `#id` and `.class`es come before its named attributes.
- Id-reference attributes (`for`, `aria-labelledby`, ...) take ids, never strings.
- Directly in `script` and `style`, strings do not compile: `json(&value)` or `Trusted(code)`.
- With `datastar`, `data-*` names are checked and values are `js!{ .. }` or typed values.

Every rule with its error: [Coming from Maud](book/src/reference/coming-from-maud.md).

## Planning workflow

1. ROADMAP.md gives the direction; GitHub issues hold everything concrete, in milestones.
2. The next step comes from the current milestone: `gh issue list --milestone 0.1`.
3. When work starts, an issue gets a branch and a plan in `docs/changes/<name>.md` as the
   branch's first commit. Open questions are decided in the plan's decision log; the
   user vetoes before the PR opens.
4. One PR per change closes the issue; its last commit moves the decisions to
   `docs/decisions/`, updates the book and ARCHITECTURE.md and deletes the plan.
5. The project skill `change` (`.claude/skills/change/`) runs this flow.

## Rules

- No em-dashes (U+2014) anywhere: docs, comments, error messages, commit messages.
  Docs and error messages are in English.
- Conventional Commits (`type(scope): subject`, at most 72 characters); CI checks every
  commit of a PR with `scripts/check-commits.sh`.
- The formatter corpus (`fmt/tests/corpus/`): examples are hand-written; never run
  `locksley fmt` over the corpus inputs. Rewrite only the expected files, with
  `LOCKSLEY_BLESS=1`.
- Ported Maud tests (files in `locksley/tests/` starting with `// Derived from
  maud-0.28.0`) get only mechanical edits, never `locksley fmt`. Safe `fmt` targets are
  the crates' `src/` directories and files you name explicitly.
- When the formatter's self-check fires ("internal formatter error"), fix the printer
  (`fmt/src/layout.rs`), never weaken the check; add the case to `fmt/tests/rules.rs`.
- A rule lives in one place (naming rule, attribute tables, the Datastar table, the `js!`
  grammar); see ARCHITECTURE.md "Invariants" before adding a second copy.
- Weigh complexity: a design answers the questions of
  [0019](docs/decisions/0019-complexity.md) before it is built.
- Comments: no `TODO`/`FIXME`, no commented-out code, no change history ("now",
  "previously", "added"). Comments say what the code cannot: an external constraint,
  an invariant, a keep-in-sync note. `just check-comments` enforces the mechanical part.
- API docs are short: one summary sentence plus what callers need (`# Errors`,
  `# Panics`, an example). Prose goes to the book, and the doc links it.
- Dependencies are pinned by `Cargo.lock` and bumped deliberately.
- No `unsafe` (`unsafe_code = "forbid"`).
