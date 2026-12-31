# Classes are a list of strings

Status: plan

Issue: #128. Decision record to write: 0029, which replaces
[0027](../decisions/0027-names-with-underscores.md).

Builds on [0003](../decisions/0003-literal-classes-and-ids.md) (literal classes and ids),
[0014](../decisions/0014-msrv.md) (Rust 1.88), [0019](../decisions/0019-complexity.md) (complexity)
and [0021](../decisions/0021-cli-check.md) (`check`, `--fix`). Starts after `migrate` (#9) is merged.

## 1. Summary

- The `class` module is a list of strings, and any class name can be in it:

  ```rust
  mod class {
      locksley::classes! {
          "card",
          "card__title",
          "md:flex",
          #[allow(dead_code)] // set by JavaScript only
          "is-dragged",
      }
  }
  ```

- A template writes `.card__title` as today, and `.!"md:flex"` for a checked name that cannot be
  written bare. `."x"` stays unchecked.
- In Rust code a checked class is `locksley::class!("md:flex")`, a `&'static str`.
- A misspelling is an error in the CSS spelling: ``unknown class `.md:flexx` ``, with the similar name.
- The middle dot is gone. `#main_nav` is `id::MAIN_NAV`.

## 2. What exists

- `names::const_name` maps `card__title` to `CARD··TITLE`, for classes and fixed ids;
  `name_of_const` is its inverse, used by the lints (`syntax/src/lint/expr.rs`, `constant_path`).
- `Generator::check_name` (`macros/src/generate.rs`) emits, per literal,
  `const _: () = check_class(class::X, "x"); let _ = class::X;`. The `let _` is for Rust 1.88, which
  does not count a use in `const _`.
- `names::classify` sorts written names: `Checked`, `Quoted`, `Unlexable` (`col-2__element`),
  `Uncheckable` (`Foo`), `Mixed` (`md:flex`).
- `ids!` is parsed in `syntax/src/ids.rs`; `find.rs` finds `html!`, `html_lazy!`, `js!` and `ids!`.
- Fixes that write quoted names are marked `unchecked`; only `migrate` applies them.
- `mod class` with constants stands in 16 files of tests, book and example, in `mod styles` and
  `mod local` of `locksley/tests/checked_names.rs`, and in the corpus of `migrate`.
- On `migrate`, `Kind::written` (`syntax/src/check.rs`) writes a class that does not lex as
  `.(class::COL_2··E)`, and the lint `constant_splice` turns the `.(class::CARD)` of a Maud
  template into `.card`. One of the two existing apps of its calibration is written that way.

## 3. Design

### 3.1 The lookup

Two designs were on the table: a generated lookup macro (A: good messages, no glob merging) and
constants under names that forget the punctuation (B: glob merging, messages with names nobody
wrote). This plan takes a third, which has the messages of A and the merging of B: **constants
underneath, and a fallback that `html!` declares itself**. It knows the name that it looks up, so it can declare a constant
of that name in an outer block. The glob import of `class` in an inner block shadows it:

```rust
// html! { p.card.crad {} } expands to, in front of the output:
{
    use class as __class;
    const _CARD: Class = None;
    const _CRAD: Class = None;
    const __NAMES: Option<&[&str]> = None;
    {
        use __class::*;
        const _: () = check_class(_CARD, "card", "unknown class `.card`", __NAMES);
        let _ = _CARD;
        const _: () = check_class(_CRAD, ..);
        let _ = _CRAD;
    }
}
```

A declared name finds the constant of the module, any other the fallback, `None`, and the
check fails with our text. `classes!` generates per name, spanned at its string:

```rust
const CARD__TITLE: &str = "card__title";
pub const _CARD_5F__5F_TITLE: Class = Some(CARD__TITLE);
```

- **The looked-up name is one to one**: `_`, then ASCII lower-case letters in upper case and digits as
  they are; every other character, capitals too, is its code between underscores. So `card__title` and
  `card--title` never share a constant.
- **The helper constant is what `dead_code` names.** It is private to the list, so it can be readable:
  the class in upper case with `_` for every character that is no ASCII letter or digit, `CLASS_` in
  front of a digit or punctuation, and a number after it if the list has that already.
  rustc does not report the looked-up constant, whose name starts with `_`, but follows it: the
  mechanism of 0013.
- **Upper case, so that no `allow` is needed**: an `allow` in generated code is an error in an app that
  forbids the lint. The one that stays is `unreachable_pub` on the looked-up constants.
- Every path in generated code is absolute, `::core::primitive::str` included. `use class as __class`
  is there because the module can hold an item named `class` itself.
- `check_class` is a `const fn` in a `const _` item, never an inline `const { .. }`.
- A class in `class!("..")` is looked up the same way.

### 3.2 What the user sees

Tried with a prototype in the real macros, on 1.99.1 and on 1.88.0 (where rustc words the frame
differently):

```text
error[E0080]: evaluation panicked: unknown class `.card__titel`
                     help: a class with a similar name exists: `card__title`
 --> src/bin/err.rs:3:37
  |
3 | pub fn a() -> Html { html! { p.card.card__titel {} } }
  |                                     ^^^^^^^^^^^ evaluation of `a::_` failed here
```

| Case | Result |
|---|---|
| Typo, bare, `.!".."`, toggled, in `html_lazy!`, in `class!` | the error above at the name, one per use |
| In a generic function that nothing calls | the same, in `cargo check` |
| Beside an unresolved name or a type error elsewhere | both are reported |
| Unused name | ``constant `NEVER_USED` is never used``, at the string `"never:used"` |
| Unused `card--title` beside a used `card__title` | reported (B misses it) |
| `#[allow(dead_code)]`, `#[expect(dead_code)]` before one name | works, also through `include!` |
| Two shared crates by `pub use shared::class::*` and an own list | all names are found |
| Two imported lists that both have `btn` | rustc's E0659, as for constants today; `"btn"` in the own list resolves it |
| Own `card__title`, imported `card--title` | both are found (B reports one as unknown) |
| Typo of an imported name, beside an own list | the error, without a similar name |
| `use shared::class;` alone | as an own list, with the similar name |
| Two glob imports and no own list | rustc's E0659, see below |
| No `class` module | rustc's E0432, ``unresolved import `class` ``, and the next row at each class |
| A `class` module of constants, as in 0.0.4 | ``the `class` module in scope has no `locksley::classes!` `` at each class |
| `non_ascii_idents`, Clippy's `pedantic`, `nursery`, `restriction`, `forbid` of `warnings` | nothing reported in generated code |
| rust-analyzer 2026-11-16, jump from a template | the declared string is the last of four or five targets (as today) |

**The similar name** comes from the list in the module itself, `__NAMES`. A similar name is
one edit or one swap of neighbours away, or differs only in case or punctuation: a linear scan,
because an edit distance over a long list could reach the limit of constant evaluation. The scan did not
with 30000 names.

**Two glob imports without an own list** make `__NAMES` ambiguous: an error at every template that
names a hidden item. The way out is an own list, which can be empty: `locksley::classes! {}`. The book
says that a module that merges lists has one. See Q2.

**Compile time**, `cargo check` with 1100 names and 11000 uses in 1000 templates, median of 9 runs:

| No checks | Today | This design | B (assessment) | A (assessment) |
|---|---|---|---|---|
| 0.38 s | 0.71 s | 1.26 s | 0.70 s | 0.50 s |

The first and the last two are from other runs; the assessment's run had today's constants at 0.68 s. The
design costs about 50 microseconds more per use. Tried without gain: one enum for the fallbacks, a check without a
function call. One check per template would save 0.15 s and report only the first typo of each.

### 3.3 `classes!` and `class!`

Entries are string literals, separated by commas, with an optional last comma. Errors, at the entry:

- an empty name or one with ASCII whitespace: ``class name `a b` contains whitespace: declare `"a"` and `"b"` ``;
- a duplicate: ``duplicate class `card` ``;
- a bare name: ``write the class as a string: `"card"` ``, so that a list has one spelling;
- an attribute other than `allow` and `expect`: ``only `#[allow(..)]` and `#[expect(..)]` are allowed
  on `classes!` entries``.

The valid entries are declared even if another is wrong, or one mistake would make every class unknown.
Both macros look through the invisible groups of a `$c:literal`, so an app's `macro_rules!` can pass names on.

Visibility needs no syntax: the constants are `pub`, and the module decides. A list in a private
module is checked for unused names, one that a library exports is not, as rustc does for constants.
A module has one `classes!`; a second is a duplicate definition for rustc.

`class!` takes one string literal and works in a `const`, but is no pattern in a `match`. The book writes
`locksley::class!` with its path: an app that imports the macro in its crate root and has `use crate::class;`
in a module gets the macro with the module, and a second import of the macro there is an error.

### 3.4 `.!"name"`

- **Grammar**: `Attribute::Class` gets `bang: Option<Tok<Not>>` between the dot and the name. The
  parser accepts `!` before anything; `check` rejects what is wrong, so the formatter still works:
  - `.!card`: ``write `.card`: a bare class is checked already``;
  - `.!(expr)`, `.!{ .. }`: ``only a string can follow `.!` ``;
  - `.!"a b"`, `.!""`: as in `classes!`.
- **Formatter**: `.!"md:flex"[on]`, without spaces, except after a name that ends in a digit: Rust reads
  the `2.` of `.m-2.!"md:flex"` as a number, so it is `.m-2 .!"md:flex"`, as for `."x"` today. The same
  holds for each fix and help text that writes classes.
- **`.!"card"`**, a name that can be bare, compiles and means the same as `.card`. The lint
  `quoted_bare_class` (deny, with a fix, like the other lints on a second spelling) reports it.
- **Error texts** that offered only the unchecked form offer both, the checked one first:
  ``write `.!"md:flex"` (checked) or `."md:flex"` (unchecked)``. For `col-2__element` this replaces
  `.(class::COL_2··ELEMENT)`. The help of `class="card w-1/2"` becomes `.card.!"w-1/2"`. `Kind::written` writes `.!"col-2__e"`.

### 3.5 Ids

- `const_name` is upper case with `-` and `_` as `_`. The id in the text stays as written.
- `main_nav` beside `main-nav` in one `ids!`:

  ```text
  error: id `main_nav` has the same constant as `main-nav`: `id::MAIN_NAV`
         help: `-` and `_` are both `_` in a constant; rename one of the ids
  ```

- `#main-nav` where `main_nav` is declared: `check_id` names the declared id:
  ``unknown id `#main-nav`: `id::MAIN_NAV` is `main_nav` ``.
- Id families do not change: their parts have no `_`.
- `#!"x"` is not part of this change (Q4).

### 3.6 Tools

- **`find.rs`** also finds `classes!` and `class!`. Other libraries have macros of these names, so a
  call without a path whose body is not strings (or, for `class!`, not one string) is not taken for
  Locksley's.
- **`check`** reports the errors of 3.3.
- **`quoted_checkable_name`** reports a quoted name that could be bare, as today; only its help stops
  naming a constant. It does not report `."md:flex"`: that a name is quoted is the user's word that nothing
  checks it. So `."md:flex"` where `.!"md:flex"` was meant is silent, unless no template uses the
  checked form: then rustc reports the name as unused. The book says so.
- **`constant_splice`** (class): `.(class!("open"))` is `.open`, `.(class!("md:flex"))` is
  `.!"md:flex"`, with a fix. **`constant_in_class_splice`** and **`class_alias`** recognise
  `class!("..")` where they recognised `class::X`.
- **The declared names**: `check --fix` and `migrate` read the `classes!` and `ids!` in the `.rs` files of
  the package around a file (the nearest `Cargo.toml`), and the file that `--names FILE` gives. The option is
  needed because the book's generator writes the list to `OUT_DIR` (Q6).
- **`constant_splice`** (id): `id::MAIN_NAV` is `#main-nav` or `#main_nav`. The lint names the id if
  one with this constant is declared there, with a fix; otherwise it names both forms without a fix (Q5).
- **`list`**: the entries of `classes!` are declarations, as those of `ids!`; `.!"x"` and
  `class!("x")` are uses. The help text says so.
- **`check --fix`** writes `.!"x"` only where it writes checked names today, for a name that cannot
  be bare only because rustc does not lex it.
- **`migrate`**: a class that cannot be bare becomes `.!"x"` if it is in the declared names, else `."x"`
  with the note on quoted names. `.(class::X)` of a Maud template becomes the one declared class whose
  0.0.4 constant is `X`, or stays, with a line in the report, if there is none or several. In
  `differences.rs`, `class!("x")` is no computed value, as `class::X` is none today.

## 4. Where each rule lives

- `syntax/src/names.rs`: `const_name` (ids), what a class name may contain, `is_bare`, the
  written forms of a class (`.x`, `.!"x"`, `."x"`).
- `syntax/src/classes.rs` (new): the input of `classes!` and `class!`, for the macro and the tools.
- `cli/src/names.rs` (new): the declared names of a package.
- `macros/src/classes.rs` (new): the looked-up and the helper names, the code of `classes!` and the
  lookup. No other crate and no app knows these names. A `Generator` collects the classes of its
  template and emits one lookup.
- `locksley/src/lib.rs`, `macro_private`: `Class`, `check_class`, the similar name. It is a second rule beside
  `edit_distance` in `syntax/src/datastar.rs`, on purpose: the runtime never depends on `locksley-syntax`,
  and the list is only known to constant evaluation.
- The naming rule in each app's generator goes away.

## 5. Tests

- trybuild, `compile_fail/`: `class-misspelled` (bare, `.!".."`, `class!`, `html_lazy!`, generic,
  similar name by edit, swap, case and punctuation, none), `toggled-class-misspelled`,
  `class-module-missing`, `class-module-constants` (replaces `class-wrong-value`),
  `class-lists-ambiguous` (two globs), `classes-macro-errors`, `class-bang-forms`, `class-unused`
  (the readable names, a pair that differs in punctuation, a leading digit, `gen`, `self`),
  `ids-macro-errors` (the duplicate), `id-misspelled` (`_` for `-`), `name-does-not-lex`.
- `locksley/tests/checked_names.rs`: every kind of name rendered; merged lists; a list from
  `include!`; `class!` in a `const`; a template in a `macro_rules!`; names passed as `$c:literal`; an item `class` in the
  module; `use crate::class;` beside `locksley::class!`. One file with `#![forbid(warnings)]`.
- `macros`: the looked-up names are distinct over all strings of up to three characters of a small
  alphabet with `_`, `-`, digits and hex letters.
- `syntax`: parse and round trip of `.!".."`, `check` cases, the lints. `fmt/tests/rules.rs` and a
  corpus case. `generated-tests`: `.!".."` in `templates.rs`, hostile names in `output.rs`.
- `cli`: `list` with declarations; `migrate` and `constant_splice` with the name declared, not declared,
  declared twice for one constant, and with `--names`.
- By hand before the PR: the jump in rust-analyzer, the compile time, `cargo check` on 1.88.

## 6. Docs

- Book: `how-to/classes-from-css.md` (the generator writes strings; merging lists; Rust code),
  `reference/classes-and-ids.md`, `syntax.md`, `coming-from-maud.md`, `checking.md`, `lints.md`
  (generated), `how-to/ids-and-families.md`, tutorial, introduction, `explanation/why-locksley.md`, README; the crate docs of `locksley`.
- ARCHITECTURE.md: bird's-eye view, code map, the invariant on `const _` checks. AGENTS.md: "How Locksley differs from Maud".
- 0029 replaces 0027, whose status becomes "replaced by 0029"; 0003 is revised, and the
  mentions in 0009 and 0021.
- The release notes come from the commit footers: how an app of 0.0.4 changes its generator and
  `class::X` in Rust code.

## 7. Commits

Each passes `just check-all`.

1. `feat(syntax)!: parse .!"name"`. AST, parser, printer, formatter, generated tests; `check` reports the
   form as not supported. Done when: the round trips cover it.
2. `feat!: declare classes as a list of strings`. `classes!`, `class!`, the lookup, `.!".."`, the error
   texts, the four lints for classes with `quoted_bare_class`, `Kind::written`, every `mod class` in
   tests, book, example and the corpus of `migrate`, which reads no list yet. One commit, because the
   book's tests compile each wrong form and compare it with the lints. Done when: 3.2 to 3.4 are tested.
3. `feat!: write id constants without a middle dot`. Done when: the character is only in 0027.
4. `feat(cli): read the declared names`. `find`, `list`, the fix of `constant_splice` for ids, `migrate`,
   `--names`. Done when: 3.6 is tested.
5. `docs: decisions and docs for class lists`. 0029; the plan is deleted.

`BREAKING CHANGE:` footers against 0.0.4: the public AST (1); the form of the `class` module, `class::X`
in Rust code, also as a pattern of `match`, and edition 2015, where the lookup does not resolve (2); the public
functions of `names` (3). In 0.0.4 no id had a `_`, so no app notices 3. If 4 changes a public type of
`locksley-syntax`, it gets a `!` too.

## 8. Complexity

The questions of 0019 answered "yes":

- **1 (a form that looks like another)**: `.!"x"` beside `."x"`: checked and unchecked, one character
  apart. It buys every class name without a new meaning for quotes, which the user rejected. A `!` too
  many is an error; a forgotten one is usually silent (3.6).
- **1 (a second way)**: `.!"card"` for `.card`: a lint, because it renders correctly.
- **2 (rejects a spelling)**: `.!card` and a bare name in `classes!`. A `!` belongs to a string, and a list
  has one spelling; as lints they would be a third form for every tool to read.
- **3 (an option)**: `--names FILE` of `check` and `migrate`. Without it neither sees a list that `build.rs`
  writes, which is what the book recommends. No new test run.
- **4 (a copy)**: the similar name beside `edit_distance` (section 4). The rules differ and need no sync.
- **6 (a heuristic)**: the similar name. Today rustc gives one; without it the error would be a step
  back.
- **6 (a heuristic)**: a `classes!` without a path is Locksley's if its body is strings. Other libraries have
  a macro of this name.
- **7 (something new to know)**: `classes!`, `class!`, `.!`, and that a module that merges lists has
  its own. The naming rule, the dot and the replacement order in generators go away.

## 9. Risks

- What was tried is a prototype; Locksley's own tests did not run on it.
- The lookup relies on name resolution: a glob import in an inner block comes before an item of an
  outer block. The Rust reference specifies it, and the tests of commit 2 pin it on both toolchains.
- `use class::*` brings everything of the module into the inner block. Only generated code
  stands there, and it uses absolute paths.
- An app with `forbid(unreachable_pub)` cannot use `classes!`; `deny` works.
- The compile time of an app with many more uses than 11000 was not measured.
- No real app was converted. The generator of an app of 0.0.4 changes by hand.

## 10. Questions

- **Q1. What does `classes!` generate?** Open: asked the user. (A) A lookup macro: typo errors in the
  CSS spelling, fastest, but lists do not merge by `pub use shared::class::*`, and the editor jumps
  to the whole list. (B) Constants that forget the punctuation: merging and the jump, but errors show
  names nobody wrote. (C) Constants with a fallback, 3.1: the messages of A, the merging and the jump
  of B, 1.26 s instead of 0.71 s in the stress test. **Recommendation: C.** A name that the user never
  wrote is left in two messages: an unused class's warning, as `CARD__TITLE` with the string underlined, and
  rustc's ambiguity errors for imported lists, as `__NAMES` or `_BTN`.
- **Q2. The similar name costs a rule for modules with two glob imports.** (A) Keep it; such a module
  needs an own list, if only `classes! {}`, and fails with rustc's ambiguity error without one. (B) No
  similar names, no rule. Call: A. A typo is an everyday error; two shared lists and no own one are
  rare, fail loudly and take one line.
- **Q3. `.!"card"`, where `.card` works.** (A) A lint. (B) An error. (C) Nothing. Call: A, deny by
  default with a fix, as the lints on other second spellings.
- **Q4. `#!"x"`, a checked id that cannot be bare.** (A) Not now. (B) In this change. Call: A. An app
  chooses its own ids, so it can choose one that is bare; an id that somebody else chose is what the
  unchecked form is for. B would also need strings in `ids!` and a second rule for the constant's
  name.
- **Q5. The fix of `constant_splice` for ids**: `id::MAIN_NAV` is `#main-nav` or `#main_nav`. (A) The
  fix writes `-`. (B) No fix if the constant has a `_`. (C) A fix if the id is found in the package's
  `ids!`. Call: C. A is a guess, which 0021 forbids, and B loses most fixes; `migrate` needs the reader
  anyway.
- **Q6. How do the tools know the list?** (A) From the `.rs` files of the package. (B) From a file
  that an option names. (C) Both. Call: C. The recommended generator writes to `OUT_DIR`, which A does not
  see, and a list written by hand should need no option.

## Decision log

Owner calls, open to a veto. **[A]** marks what a template author sees.

- Q1 **[A]**: open, recommendation C.
- Q2 **[A]**: A. Q3 **[A]**: A. Q4 **[A]**: A. Q5: C. Q6: C.
- C1 **[A]**: only `allow` and `expect` before a name; no doc comments, because nothing shows them.
- C2 **[A]**: `quoted_checkable_name` does not ask for `.!` where a name cannot be bare: quotes
  are the user's word for "unchecked".
- C3: an unknown class in a module that merges lists gets a similar name only from the own list.
- C4: one error per use, not per template, for 0.15 s in the stress test.
- Complexity ([0019](../decisions/0019-complexity.md)): "yes" to 1 (twice), 2, 3, 4, 6 (twice) and 7,
  with the reasons in section 8.
- Plan review, one round: its findings are in the text. Not taken: one constant per name without the helper.
  It is less code, but the warning for an unused class would say `CLASS_CARD_5F__5F_TITLE`.
