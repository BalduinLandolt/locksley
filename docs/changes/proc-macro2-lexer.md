# proc-macro2 1.0.113: reserved prefixes in the tools

Status: decisions

Issue: [#83](https://github.com/BalduinLandolt/locksley/issues/83); related: #78 (the
formatter's self-check). Decisions this plan builds on:
[0010](../decisions/0010-formatter-whitespace-only.md) (whitespace only),
[0017](../decisions/0017-generated-tests.md) (a PR never fails for a case it did not cause).

## Summary

- `p#"x"`, `section#main` and any other id glued to the name or class before it is an error in
  `locksley fmt`, as it is for rustc since edition 2021. `p #"x"`, `p # "x"` and
  `section #main` keep working and are printed as today.
- The error names the cause and the way out: ``the file does not lex as Rust: `section#` is
  read as a reserved prefix (Rust 2021): write a space before `#`, or close the string before
  it ``.
- What `html!` accepts does not change: it gets rustc's tokens.
- No upper bound on `proc-macro2`; the lockfile moves to 1.0.113, and a monthly job tests
  the tools with the newest dependencies the manifests allow.

## Facts, by experiment

rustc 1.99.1, a proc macro that prints its tokens:

| Text | 2018 | 2021 | 2024 |
|---|---|---|---|
| `p#"x"`, `p# "x"`, `p#x`, `p#(x)`, `a"b"` | tokens | error: prefix is unknown | same error |
| `p #"x"` | tokens | tokens | error: invalid string literal |
| `p # "x"`, `p #x` | tokens | tokens | tokens |
| `'a"s"`, `'a "s"` | tokens | tokens | tokens |
| `r#a#"x"`, `##` | tokens | tokens | error |

So the glued form belongs to editions 2015 and 2018 only. The issue names edition 2024; that
edition reserved `#"`, the prefix rule is from 2021.

`proc-macro2`'s fallback lexer, each release from 1.0.107 to 1.0.113 (the newest):

- 1.0.107 to 1.0.109 read all of the above. (1.0.109 and later reject `"a"_`, as rustc does.)
- 1.0.110 and later reject a name directly before `#`, `"` or `'`. That includes `'a"s"`,
  which rustc accepts.
- 1.0.112 and later also reject `0x1.(x)`. `##` and `#"x"` are still read.

`locksley fmt` today: with 1.0.107 it rewrites `p#"X"` to `p # "X"`, `section#main` to
`section #main`, `p #"X"` to `p # "X"` and `p.a-0x1.(x)` to `p.a-0x1 .(x)`. It never prints
the glued form (`Code::push` in `fmt/src/layout.rs`), so its output lexes under every version
and edition. With 1.0.113 the first, second and fourth stop with "the file does not lex as
Rust: cannot parse string into token stream" at the right position; the third still works.

With 1.0.113, and also with every dependency at its newest, the tests of `locksley-syntax`,
`locksley-fmt`, `locksley-cli` and `locksley-generated-tests` pass except three that read
`p#"quoted-id"` in `syntax/tests/corpus/attributes.txt`; behind it they also stop at
`.a.b#c{}` in `spacing.txt`.

## Design

- `fmt/src/joins.rs`: `reserved_prefix(rest) -> Option<(&str, char)>`, the name and the
  character after it when `rest` starts with a name directly before `#`, `"` or `'`. Not the
  start of a literal or raw identifier (`b"`, `b'`, `r#"`, `r#self`): those are malformed for
  another reason.
- `fmt/src/lib.rs`: `lex_error` also takes the source, and uses it at the error's position to
  write the message above. It goes on ", or close the string before it": after a
  missing `"` the lexer stops inside or at the end of the next string (`"/books#top"`). Before
  a `'` it goes on ", or write strings in double quotes" (`title='btn wide'`). Other lex errors keep the lexer's message. For `'a"s"` the same
  message appears; its remedy is right there too (`'a "s"` is the same tokens to rustc).
- Manifests: `locksley-fmt` requires `proc-macro2` 1.0.113, because its behaviour and tests
  depend on it. The other crates keep 1.0.107: they work with both.
- `syntax/tests/corpus/attributes.txt`: `p#"quoted-id"` becomes `p #"quoted-id"` and
  `p # "quoted-id"`, the two forms that lex everywhere in the tools. `spacing.txt`:
  `.a.b#c{}` becomes `.a.b #c{}`.
- `just test-newest-deps`: `cargo update` and the tests of the four crates above; a `trap` puts
  the old `Cargo.lock` back, also when a test fails. A job in `monthly.yml` runs it and reports like the others.

The rules of `rustc_rejects` in `joins.rs` stay: `##` and `#"a"` still need them, and the
others are the self-check's own copy of what the printer must not do.

No edits in `syntax/src/check.rs` or `fmt/src/layout.rs`.

## Tests

- `fmt/tests/rules.rs`: the message and position for `section#main`, `p# "x"`, `b#main`,
  `br#main`, `'a"s"` and an unclosed string; malformed literals and other lex errors keep the
  lexer's message; `p #"x"` is formatted to `p # "x"`.
- The syntax corpus, as above. No trybuild case: `html!` does not change.

## Docs

`book/src/reference/formatting.md` (what happens to a file that does not lex, and why
`section#main` is one), `parse_str`'s `# Errors`, ARCHITECTURE.md (the self-check's malformed literals, testing),
CONTRIBUTING.md and AGENTS.md (the recipe), a decision record (the next free number, taken at cleanup after the rebase).

## Commits

1. `fix(fmt)!: explain reserved prefixes, require proc-macro2 1.0.113`. Done when the tests
   above and `just check-all` pass with 1.0.113 in the lockfile. Footer `BREAKING CHANGE:`.
2. `ci: test the tools with the newest dependencies monthly`. Done when
   `just test-newest-deps` passes and leaves `Cargo.lock` as it was.
3. `docs: decision record for the proc-macro2 lexer` (cleanup; deletes this plan).

## Risks

- A crate on edition 2018 that writes `section#main` can no longer format that file until the
  space is added. The message says so.
- A file with `'a"s"` anywhere (only possible inside a macro call) is not formatted, although
  rustc accepts it. That is a limit of `proc-macro2`, already there for anyone who installs
  the CLI today.
- After the bump no test runs with `proc-macro2` 1.0.107, which `locksley-syntax` and
  `locksley-macros` still allow. The macros get rustc's tokens, so little depends on it.
- The monthly job sees a lexer change up to a month late.

## Questions

- **Q1 (visible to template authors): does `p#"x"` stay supported in the tools?**
  A: no, a clear error. B: insert the space before lexing. C: hold `proc-macro2` at 1.0.109.
  Call: A. No edition since 2021 compiles it, so B is a second lexer pass in front of the
  first for code that does not compile, and C is Q2.
- **Q2: bump, or an upper bound?** Call: bump. A bound in `locksley-syntax` would reach every
  app through `locksley-macros` and conflict with any crate that needs a newer version; a
  bound only in the CLI would work but freezes a lexer that accepts what rustc rejects.
- **Q3: raise the minimum?** A: everywhere. B: only in `locksley-fmt`. C: nowhere.
  Call: B. The CLI then behaves the same for everyone; apps are not asked for a version that
  the macros do not need.
- **Q4: where does the newest-version test run?** A: every PR. B: monthly. Call: B, as for
  toolchain drift: a release of a dependency must not fail an unrelated PR.
- **Q5: only `proc-macro2`, or all dependencies?** Call: all, because `cargo install
  locksley-cli` ignores the lockfile. (`cargo update` stops at versions that support our
  `rust-version`; that makes no difference today.)
- **Q6: is it a breaking change?** Call: yes. With 1.0.107 the formatter accepted (and
  repaired) such files, and in edition 2018 they compile.

## Decision log

Visible to template authors:

1. (Q1) `locksley fmt` does not support `p#"x"` or `section#main`; it reports them with the way
   out. No edition since 2021 compiles them, and `html!` does not change.
2. The message also says "or close the string before it", or "or write strings in double quotes"
   before a `'`: after a missing `"` or in `title='btn wide'` the space alone would not help.
3. (Q6) The change is breaking: files that were formatted are now reported.
4. `m!('a"s")`, which rustc accepts, is refused as well, because `proc-macro2` does not lex it.
   The book and the `BREAKING CHANGE` footer say so. Rejected: a lexer pass of our own.

Commit 1:

5. (Q2) `proc-macro2` moves to 1.0.113 without an upper bound: a bound would reach every app.
6. (Q3) Only `locksley-fmt` raises its minimum; the parser and the macros work with 1.0.107.
7. The self-check's own join rules stay: `##` and `#"a"` still need them.
8. Accepted: names are recognised with `is_alphanumeric`, not the lexer's Unicode tables, which
   affects only the message for rare characters.
9. Accepted: `k#main` is still formatted; 1.0.113 reads `k#` as a keyword prefix. No HTML
   element is called `k`.

Commit 2:

10. (Q4) The newest-dependencies test runs monthly, not on PRs: a PR never fails for a release it
    did not cause.
11. (Q5) It updates all dependencies, because `cargo install` ignores the lockfile.
12. The recipe uses bash: dash skips the `EXIT` trap on Ctrl-C and would leave `Cargo.lock`
    changed.

Reviews (plan, code, branch): no finding rejected.
