# 0027. Names with `_` have a middle dot in their constant

Status: accepted (2026-12-31)

## Context

Class names in the BEM style (`card__title--active`) are common, and were only possible as quoted,
unchecked names ([0003](0003-literal-classes-and-ids.md)). In an existing app 396 of 1107 class
names have a `_`. `CARD__TITLE` is the constant of `card--title`, and the names with `-` already use
every upper-case ASCII identifier, so a `_` needs another character. One constant for both spellings
does not work: that app has a class `case__page` next to `case--page`.

## Decision

- **A `_` is a middle dot, U+00B7, in the constant**: `card__title` is `CARD··TITLE`. A `-` stays
  `_`, so no constant changes its name.
- **For classes and fixed ids alike**, one rule without exceptions. Not for the parts of an id
  family, where `_` joins the parts of the function's name ([0009](0009-id-families.md)).
- **Why this character**: rustc and Clippy take it by default (one exception below), monospace fonts
  have it, and it is easy to tell from `_`. Rejected: tie characters and the low macron (`uncommon_codepoints` warns
  by default), the fullwidth low line (the same, and it looks like `__`), the katakana dot (two
  columns wide), the modifier apostrophe (reads as a quote).
- **Rejected: ASCII constants.** A lower-case word (`CARD__title`) cannot express `col_2`, and a
  letter for `_` (`CARDuuTITLE`) is hard to read. Both need an `allow` of `non_upper_case_globals`,
  whose advice names another class.
- **No macro that names the constant.** Templates write the class, and toggles cover conditional
  classes. Only a class passed as a value needs the constant, and rust-analyzer completes it.
- **A name that Rust does not lex is an error in the tools too** (`.col-2__element`: `2__e` is a
  malformed number). Its checked form is the splice of the constant, which `constant_splice` does
  not report.

## Consequences

- An app's generator needs one more replacement, `_` by `·` before `-` by `_`. A generator without
  it is a compile error at the first use.
- `confusable_idents`, on by default, warns about two names with `_` that differ only in `0` and
  `o` or in `1` and `i` (`step__0`, `step__o`). Only an `allow` in the crate root silences it.
- `non_ascii_idents` and `clippy::disallowed_script_idents`, both off by default, reject the dot. An
  app that turns one on quotes its names with `_` and allows the lint `quoted_checkable_name`.
- Issue #128 (a lookup table of strings) would replace the constants, and with them this character.
