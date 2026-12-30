# Checked names with `_`

Status: decisions

Issue: #123. Milestone 0.1.

Builds on [0003](../decisions/0003-literal-classes-and-ids.md) (literal classes and ids, the
naming rule), [0009](../decisions/0009-id-families.md) (function names of id families),
[0002](../decisions/0002-strictness-rule.md) (strict about names),
[0019](../decisions/0019-complexity.md) (complexity) and
[0021](../decisions/0021-cli-check.md) (lints and fixes).

## 1. Summary

- `.card__title` and `.card__title--active` compile to a checked constant, like `.card-title`.
  Today they are errors, and only the unchecked `."card__title"` compiles.
- No constant that exists today changes its name.
- A `_` is a middle dot (U+00B7) in the constant:

  | Name | Constant |
  |---|---|
  | `card-title` | `CARD_TITLE` (as today) |
  | `card--title` | `CARD__TITLE` (as today) |
  | `card_title` | `CARD·TITLE` |
  | `card__title` | `CARD··TITLE` |
  | `card__title--active` | `CARD··TITLE__ACTIVE` |

- The same for fixed ids (`#main_nav` is `id::MAIN·NAV`). Id families stay as they are.

## 2. What exists

- `syntax/src/names.rs`: `is_checkable` (`[a-z][a-z0-9-]*`), `const_name`, its inverse
  `name_of_const`, `classify`, and the help texts `RULE_HELP` and `ID_RULE_HELP`. Everything else
  asks this module: the check, code generation for templates, `js!` and `ids!`, the lints.
- **The lexer needs no change.** `.card__title--active` parses today, in rustc and in the tools;
  only `check` rejects it. The parser and the formatter do not ask `is_checkable`, so `fmt`
  prints such names already.
- `check_class(class::X, "x")` compares the constant's value with the name when compiling. So a
  wrong mapping is never silent: a name either has its own constant or does not compile.
- `book/src/how-to/classes-from-css.md` holds the generator an app copies into its `build.rs`.
  It rejects names with `_`.

**Names in an existing app** (about 1100 templates; every class in its CSS and templates):

| | Count |
|---|---|
| Class names | 1107 |
| with `_` | 396, all `__` between words that start with a letter |
| with `--` next to `__` in one name | 23 |
| with `-` before the first `_` (`site-footer__inner`) | 150 |
| Pairs that differ only in `-` and `_` | 1: `case__page` (an element) and `case--page` (a modifier), both used in templates |
| Words after `_` that start with a digit | 0 |
| Literal ids with `_` | 0 |

## 3. The constant's name

**The limit.** Today's mapping already reaches every identifier of `A-Z`, `0-9` and `_` that
starts with a letter: `CARD__TITLE` is `card--title`. So if existing constants stay and all names
differ, a name with `_` needs something else in its constant: a lower-case letter, a character
outside ASCII, or a leading `_`. A leading `_` is out, because rustc never reports such a
constant as unused, and dead classes would go unnoticed.

| | A: words in lower case | B: a letter for `_` | C: a middle dot for `_` |
|---|---|---|---|
| `card_title` | `CARD_title` | `CARDuTITLE` | `CARD·TITLE` |
| `card__title` | `CARD__title` | `CARDuuTITLE` | `CARD··TITLE` |
| `card__title--active` | `CARD__title__ACTIVE` | `CARDuuTITLE__ACTIVE` | `CARD··TITLE__ACTIVE` |
| Names it cannot express | `col_2`, `a_-b`, `a_` | none | none |
| The app's generator | a loop over the characters | one more `replace` | one more `replace` |
| rustc's lint `non_upper_case_globals` | needs an `allow`; its advice is wrong | needs an `allow`; its advice is wrong | silent |
| Typing it by hand | plain | plain | hard on most keyboards |

All three keep the four spellings apart, and with all three rustc suggests the right constant
after a typo (tried with the pinned toolchain).

**Chosen by the user: C**, because the constant is rarely typed. The plan had recommended A, as the
most readable. C expresses every name, and needs no `allow`.

**Checked** with 1.99.1 (pinned) and 1.88 (MSRV):

- **One exception, found in the review:** `confusable_idents`, on by default, warns about two
  names with a dot that differ only in `0`/`o` or `1`/`i` (`step__0` and `step__o`). Only an
  `allow` in the crate root silences it. The existing app has no such pair. Asked the user.
- Otherwise no warning from rustc or from clippy with the workspace's lints, `clippy::all` and
  `clippy::pedantic`, under `#![deny(warnings)]`, whether the constant is written or made by a
  macro with `Ident::new`.
- rustc's errors print the constant and suggest the right one after a typo.
- rustfmt leaves it alone. rust-analyzer (2026-06-01) completes it from `class::CARD` and has no
  diagnostic for it; `CARD__TITLE` gets its style hint, as today.
- Two lints that are off by default reject it: `non_ascii_idents`, and
  `clippy::disallowed_script_idents`, which calls the dot Avestan. An `allow` on the module does
  not help. The book says so.

**Which character.** Each tried as `CARD··TITLE` with rustc 1.99.1 and 1.88, which agree, and drawn
in DejaVu Sans Mono, Fira Code and Liberation Mono. NFC leaves all of them as they are.

| Character | rustc by default | Beside `_` |
|---|---|---|
| U+00B7 middle dot | clean | distinct; in every font tried |
| U+203F undertie, U+2040 character tie, U+2054 inverted undertie | `uncommon_codepoints` | distinct; missing in many monospace fonts |
| U+FF3F fullwidth low line | `uncommon_codepoints` | like `_`; two columns wide |
| U+30FB katakana middle dot | clean | distinct; two columns wide, in no monospace font here |
| U+A78F sinological dot | `uncommon_codepoints` | like U+00B7; in no monospace font here |
| U+02CD low macron | `uncommon_codepoints` | a short `_` |
| U+02BC modifier apostrophe | clean | distinct, but reads as a quote |
| U+A789 modifier colon | does not lex | like `::` |
| U+01C0 dental click | `uncommon_codepoints` | like `I` or `l` |

A scan of all punctuation, symbols and modifier letters found 31 clean characters. The only
ones that suggest a `_` are U+02EC and U+A788, a low caron and a low circumflex, which few fonts
have. `confusable_idents` compares names with any character outside ASCII, so no choice avoids that
exception: with each character that lexes, rustc warns about `STEP..0` next to `STEP..O` and `LIST..1`
next to `LIST..I`, and with plain `_` it does not (tried, 1.99.1 and 1.88). **U+00B7 stays.**

**Rejected: A with the first word in lower case too**, if the name has a `_`: `card__title` is
`card__title`, the name itself. For names without `-` this reads best. But `site-footer__inner`
becomes `site_FOOTER__inner` (A: `SITE_FOOTER__inner`), and 150 of the 396 names are like that. The
case of the first word would depend on what comes later, and the fixed id `user___access` would
have the name of the function of the family `user-(i64)-access`.

**Rejected: `_` stays `_`** (`card__title` and `card--title` both `CARD__TITLE`). It has the
simplest generator and needs no `allow`, and it is safe, because the value is compared. But an app with
both names cannot check both: the generated module defines one constant twice, and one name has to be
quoted. The existing app has such a pair, and element and modifier of one word are ordinary
BEM. `constant_splice` could also no longer tell which literal to write.

**Rejected: changing the constants of names with `-`.** It breaks every app and only moves the
problem to the more common names.

### The rule

- **Checkable**: `[a-z][a-z0-9_-]*`.
- **Constant**: upper case, `_` becomes `·`, then `-` becomes `_`. The way back is the same in
  reverse, and counts only if `const_name` gives the same constant again.

## 4. What changes for the author

```rust
// before: not checked
html! { article."card" { h2."card__title"."card__title--active"[active] { (title) } } }
// after
html! { article.card { h2.card__title.card__title--active[active] { (title) } } }
```

The generator of the book changes one line:

```rust
class.to_ascii_uppercase().replace('_', "·").replace('-', "_")
```

- **An app whose generator maps `_` to `_` today** gets rustc's "cannot find value `CARD··TITLE`",
  with `CARD__TITLE` as the similar name. The book gives the new line.
- **Rust code that names a constant**: completion, or a copy from the generated file. `CARD__TITLE`
  by mistake is `card--title`, which compiles if the app has it; the book warns.
- **Templates do not need the dot in the usual cases**: `.card__title--active[active]` toggles, and
  `.open[open].closed[!open]` chooses. A class passed as a value needs the constant. A macro that
  names it is left out: a second way to write a constant, for a rare case.

## 5. The tools

| Tool | Behaviour |
|---|---|
| `fmt` | No change |
| `quoted_checkable_name` (`warn`) | Reports `."card__title"` too; `--fix` writes `.card__title`. As for every name, the app then needs the constant |
| `constant_splice` (`deny`) | `.(class::CARD··TITLE)` becomes `.card__title` |
| `constant_id_new`, help on `id="x"` and `class="x"` | Offer the literal for names with `_` |
| `migrate` (branch `migrate`) | `is_checkable(&str) -> bool` keeps its shape. `class="card__title"` becomes `.card__title` instead of the quoted form, and `.card__title` needs no fix |
| `list` | Writes names as they render (`card__title`), never constants. No change; one test with such names |

**One limit is Rust's.** `.col-2__element` does not lex: rustc reads `2__e` as a number with an
exponent. The way out is `."col-2__element"`. The lints know this (`is_bare` in `lint/template.rs`),
so no fix writes it. The helps on `class="x"`, `id="x"` and `for="x"` (`check.rs`) ask only
`is_checkable` and would recommend it, as they do for `m-2e` today. They get the lexing test too,
from one function in `names.rs` that `is_bare` also uses. `locksley check` reports `.col-2__element` and
`.m-2e` with an error of its own, which offers `.(class::COL_2··ELEMENT)` (checked) and the quoted
form.

**Datastar**: in `data-class:card__title` the `__` starts a modifier. That stays an error.

## 6. Where the rule lives

Only `names.rs`: `is_checkable`, `const_name`, `name_of_const`, `RULE_HELP`, `ID_RULE_HELP`.
`is_segment` and the family scheme do not change;
families get a help text of their own, because `ID_RULE_HELP` would promise them `_` (`check.rs`
in `family_diagnostic`, and the family errors in `ids.rs`).

## 7. Tests

- `names.rs`: the table of section 1; `_a` stays outside; every name of up to six characters over `a`, `2`, `-` and `_` maps to a distinct constant
  and back.
- `compile_fail/class-name-unchecked.rs`: `.foo_bar` compiles now, `._foo` replaces it. `class-misspelled.rs`:
  a misspelled `.card__titel`, and `.card__active` where only `card--active` exists.
- `locksley/tests/checked_names.rs`: `card__title`, `card--title`, `card_title` and `card-title`
  side by side; `#main_nav` through `ids!`, in `for=` and in `js!`.
- `cli/tests/check.rs`: `--fix` on `."card__title"`, `."col-2__element"`, `.(class::CARD··TITLE)`.
- `syntax/tests/check.rs`: the helps on `class="col-2__element"` and `for="col-2__element"` do not
  offer the unquoted name; `#task_a-(1)` stays an error, with the family help.
- `generated-tests`: `x__y` is among the generated names already; add `x__y--z`.

## 8. Docs

- `how-to/classes-from-css.md`: the generator (a doctest), and how to name a class in Rust code.
- `reference/classes-and-ids.md`: the naming rule. `tutorial/classes-and-ids.md`: one sentence.
- `reference/coming-from-maud.md`, `how-to/ids-and-families.md`: the rule where it is quoted.
- "Write the kebab-case name" (after rustc's suggestion) in `reference/classes-and-ids.md` and 0003
  becomes "write the name as in the CSS".
- ARCHITECTURE.md's line on `names.rs`; the record 0027; 0003 and 0009 link it.

## 9. Commits

1. `docs(changes): plan for underscore-names`
2. `feat: check class and id names with _`: `names.rs`, `ids!`, the help texts and all tests. One
   commit, because the check, code generation and the lints follow `is_checkable` at once. Done
   when section 7 passes in `just check-all` and `just test-generated`.
3. `docs: names with _ in the book and the decisions`. Done when the book's doctests pass.

Not breaking for apps: everything that compiles today compiles and renders the same. Breaking for
users of `locksley-syntax`: `NameKind` gets the variant `Unlexable`. So commit 2 is marked `feat!`
with a `BREAKING CHANGE:` footer.
`locksley check` reports more: `quoted_checkable_name` (a warning), and `constant_splice` (denied)
in an app that already has a constant with a dot, and an error on
names that rustc does not lex, also without `_` (`.m-2e`).

## 10. Complexity

The questions of [0019](../decisions/0019-complexity.md) with a "yes":

- **1 (looks alike, means something else)**: `CARD__TITLE` and `CARD··TITLE` are two classes. It
  buys that both can be checked. Templates show only the names.
- **4 (a copy of a rule)**: the generator in the app's `build.rs` is a copy already; it gets one more
  `replace`. A difference is a compile error at the first use.
- **6 (more general than today's cases)**: single `_` and ids with `_` do not occur in the
  existing app. One rule for all names is smaller than an exception.
  Names that rustc does not lex have no real template either: their error, `NameKind::Unlexable` and
  `names::is_bare` exist because the helps and fixes would otherwise recommend BEM names that do not
  compile (`col-2__element`), and because the tools reported such names before.
- **7 (something new to know)**: an app with `_` in names needs the new line in its generator, and
  completion or a copy for the dot in Rust code.

2, 3 and 5: no.

## 11. Risks

- An app that quotes its BEM names today gets many `quoted_checkable_name` warnings at once.
  `--fix` handles them, after the generator is updated.
- A character that few keyboards have. Only Rust code that names such a constant meets it.

## 12. Questions

- **Q1: which constant for a name with `_`?** A (words in lower case), B (a letter for `_`), C (a
  middle dot). The user: C.
- **Q2: ids too?** Options: classes only; fixed ids too; families too. Call: fixed ids too, because
  one rule needs no exception. Not families: `_` in their function names joins segments and
  marks holes, and no template needs it.
- **Q3: should `col_2` be checkable?** With C it is, as `COL·2`.
- **Q4: who silences `non_upper_case_globals`?** Nobody: C does not trigger it.

## Decision log

(V) marks what a template author sees.

Complexity ("yes" to 0019, section 10):

1. Question 1: `CARD__TITLE` and `CARD··TITLE` look alike and are two classes. Both can be checked.
2. Question 4: the generator in an app's `build.rs` copies one more replacement.
3. Question 6: ids and single `_` have no real template yet; one rule is smaller than exceptions. The
   same for names that rustc does not lex; without the check, helps would recommend them.
4. Question 7: an app with `_` in names needs the new generator line, and completion or a copy to get
   the dot in Rust code.

Design:

5. (V) A `_` is a middle dot in the constant; the user, over the recommended `CARD__title`.
6. (V) The character is U+00B7; of the alternatives the user asked for none is better (section 3).
7. (V) `confusable_idents` warns about `step__0` next to `step__o`; documented, not avoided, because
   every character outside ASCII has it. The user has been asked and has not answered yet.
8. (V) Fixed ids too, id families not. Owner call: one rule for all names.
9. (V) The dot in Rust code comes from completion or a copy. No macro for it: toggles cover
   conditional classes, and a class passed as a value is rare.
10. (V) An app that turns on `non_ascii_idents` or `clippy::disallowed_script_idents` quotes its names
    with `_` and allows `quoted_checkable_name`.

Implementation:

11. (V) A name that rustc does not lex (`.col-2__element`, `.m-2e`) gets an error of Locksley's own in
    templates, `ids!` and `js!`. The tools reported those with `_` before, by accident.
12. (V) No help or fix recommends such a name unquoted, or one with a trailing `-`; the helps offer the
    splice of the constant where that is checked.
13. (V) Id families have a help text of their own, without `_`.
14. The feature commit is `feat!`: `NameKind` in `locksley-syntax` gets a variant. Apps are not
    affected.

Reviews: the plan once, the branch three times, no critical findings; all warnings fixed. Accepted:

15. The help on `for="col-2__element"` is the general one, as for `for="Big"`.
16. A family such as `#row-2e-(x)` is not reported by the tools, as before; rustc reports it.
17. `fragments_that_rustc_lexes` lists floats such as `2e3` as not lexing, as before; no name can hold
    one.
