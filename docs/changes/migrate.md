# `locksley migrate`: Maud to Locksley, template by template

Status: decisions

Issue: #9. Milestone 0.1, step 5 of the ROADMAP.

Builds on [0002](../decisions/0002-strictness-rule.md) (strict about names),
[0005](../decisions/0005-head-order.md) (head order),
[0011](../decisions/0011-value-checks.md) (`srcdoc`, URLs),
[0015](../decisions/0015-raw-text.md) (`script` and `style`),
[0016](../decisions/0016-leading-newline.md) (leading newlines),
[0019](../decisions/0019-complexity.md) (complexity) and
[0021](../decisions/0021-cli-check.md) (`check`, `--fix`).

## 1. Summary

- `locksley migrate src/books.rs:12` prints the Locksley form of the Maud 0.28 template there,
  ready to paste, and reports what is left to do. With `--write` it replaces the template in the
  file. A path without a line means every Maud template in it.
- **The unit is one macro call.** `html! { .. }` becomes `locksley::html! { .. }`; imports,
  types, impls and every other byte of the file stay. So nothing outside the call starts to
  render differently, unless a macro around it matches on its tokens; the report names that.
- `locksley check --fix` learns the literal forms: `id="x"`, `class="a b"`, `for="x"`.
- The book gets a page on moving an app by hand or with the tool, and one table of the forms that
  compile in both libraries and render differently.

## 2. What exists

- **Maud 0.28 has Locksley's names**: `html!`, `html_lazy!`, `Html`, `HtmlLazy`, `ToHtml`,
  `Output`, `DOCTYPE`, `display`, and `Markup` as a deprecated alias of `Html`.
- **The feature `maud`** lets either kind of template splice the other's `Html`, and `From`
  converts both ways. Without it such a splice does not compile.
- **`syntax/src/find.rs`** decides whether a bare `html!` is Locksley's and leaves out the others.
- **`cli/src/fix.rs`** applies fixes in rounds, compile errors first, never adds an error, and
  formats the changed templates.
- **`syntax/src/check.rs`**: only a misplaced id or class has a `Fix`. The errors on `id="x"`,
  `class="a b"`, `for="x"`, `.Foo`, `.md:flex` and an unknown `data-*` name have help only.
- **Calibration** with the Maud templates of two existing apps, only the paths replaced and
  `check --fix` run:

| | First app | Second app, larger, much Datastar |
|---|---|---|
| Templates | 192 | about 1100 |
| Written with | constants, `.(class::X)` | literals, `class="card lead"`, `.card__title` |
| Errors without `datastar` | 9, all `for="x"` or `aria-*="x"` | 1031: 952 literal `class`, 35 literal `id`, 20 id references, 24 others |
| More with `datastar` | 13 | 166: 104 names that are not Datastar's, 61 string values, 1 other |

  Before 0027 the second app had 1514: 483 class names with `_`, all of which are checked names now.
  By count, the fixes of 3.4 leave 7 of the 24 others of the second app (17 are blocks such as
  `class={ "a " (x) }`; left are 6 event handlers and an `aria-labelledby={ .. }`) and, with
  `datastar`, the 61 string values and the 1 other. A search by line
  found no head there with a second class next to a literal `class`. The second app is on Maud 0.27, whose template syntax is
  the same.

**Forms that compile in both and render differently**, each rendered with both:

| | Template | Maud | Locksley |
|---|---|---|---|
| D1 | `div data-indicator:busy .card {}`, also `data-a__b ."card"` | `class="card" data-indicator:busy` | `data-indicator:busy.card`, no class |
| D2 | `script { "a < b" }`, also `style` | `a &lt; b` | `a < b` |
| D3 | `textarea { "\nx" }`, also `pre`, `listing`, also computed | the browser drops the newline | the newline is kept |
| D4 | `iframe srcdoc="<p>Hi</p>"`, also computed | a paragraph | the text `<p>Hi</p>` |
| D5 | `li.active[on].item {}`: the first class has a condition, a later one has none | `class=" itemactive"` | `class="item active"` |
| D6 | `a href=(url)` with a scheme outside the rule or whitespace first | the URL | `about:invalid#locksley` |
| D7 | `p title=(x)`, `.(x)`, `#(x)`, where `x` has `ToHtml` and `Display` | the text of `ToHtml` | the text of `Display` (0011) |
| D9 | `iframe srcdoc=(html! { .. })` with `&` or `<` in its text | reads that text as HTML | the text |
| D8 | `p { (x) }`, where `x` has Maud's `ToHtml` and `Display` | the text of `ToHtml` | the text of `Display` |
| D10 | `p title=(next()) class={ (next()) }` after the fix of 3.4, where both change one counter | runs `title` first | runs `class` first |

`input value="x"required;` differs too: Maud drops `required`. Locksley rejects it, and the
repair turns the attribute on.

**D8 is a bug that exists without any tool**: `render_to!` takes `Display` where Locksley's
`ToHtml` is missing. It is fixed in a change of its own (#122, C2), which commit 3 needs: with the feature
`maud`, `render_to!` tries Locksley's `ToHtml`, then Maud's, then `Display`. Reviewers built that
into a copy of the crate: 27 kinds of value render as in Maud. This plan needs it. The same
change:
- calls the type's `append_html_to`, as Maud does, not its `to_html`;
- gives `locksley::HtmlLazy` Maud's `ToHtml`, so a converted `html_lazy!` fits into a Maud
  template;
- stops importing `macro_private::*` around the app's expression, which shadows the app's own names
  there (`(Step::One)` does not compile, a constant `URL_REJECTED` renders Locksley's).

## 3. Design

### 3.1 The command

```text
usage: locksley migrate [--write] [--config FILE] [--datastar | --no-datastar] PATH[:LINE]...

  PATH         every template that is visibly Maud's in this file or directory
  PATH:LINE    the templates that start in this line
  --write      replace the templates in their files instead of printing them
```

Stdout has the converted templates, each after a line `// src/books.rs:12` if there are several;
stderr has the report. So `locksley migrate src/books.rs:12 | wl-copy` works. There is no diff
output: `--write` and `git diff` show one. A `PATH` is required.

Exit status: 0 without errors; 1 if an error is left in a converted template or one was not
converted; 2 if it could not be done (arguments, unreadable files, files that are not Rust
or have a byte order mark or `\r`).

Before:

```rust
use maud::{Markup, html};

fn field(name: &str) -> Markup {
    html! {
        div id="new-book" data-indicator:busy .card.Wide {
            label for="new-title" class="field-label" { (name) }
        }
    }
}
```

After `--write`, without `datastar`:

```rust
use maud::{Markup, html};

fn field(name: &str) -> Markup {
    locksley::html! {
        div #new-book.card."Wide" data-indicator:busy {
            label.field-label for=#new-title { (name) }
        }
    }
}
```

This does not compile yet: the function returns Maud's `Html`. rustc says so and suggests
`.into()`. The tool does not write it, because it does not know the type that is wanted; in a
splice, `.into()` would be an error. The page (3.6) shows the shorter way for a whole file.

### 3.2 Which template

- **By line**, the user says that it is Maud's. Each outermost `html!` or `html_lazy!` with braces
  that starts in the line is taken, also from an app's prelude or as `super::html!`. A call that
  is visibly Locksley's is reported as not converted, and so is a line where none starts (exit
  status 1). All lines of a file are
  looked up in the text as it was read, before anything is replaced.
- **By path**, only calls that are visibly Maud's: `maud::html!`, or a bare one that a `use` of
  `maud` binds. The others are listed: "not converted: it is not visible here whose `html!` this
  is; name its line to convert it".
- For that, `find.rs` tells `Maud`, `Locksley` and `Unknown` apart, in the function that decides
  it now. `nested` gets the names that are bound around the template; today it takes every bare
  call inside a template for Locksley's, which `check` gets wrong too in a file with
  `use maud::html;`.
- **Templates nested in it** are converted with it. One that is visibly Locksley's already stays,
  so converting from the inside out works (in the first app 38 of the 192 templates are nested). If
  another one cannot be converted, the outer one is not converted either.
- Not converted, with the reason: a body of `macro_rules!` (the call it ends up in decides whose
  macro it is), `html!(..)` and `html![..]` (write braces), a macro under another name, a
  template that does not parse.

### 3.3 Conversion

Each call is converted on its own, in the text of its file without the bodies of the other
functions and templates (C19), so an error in one template does not hold up another. Only the new
text of the call goes into the file.

1. **Read it as Maud.** `parse_maud` is `parse_str` without the rule that continues a `data-` name
   at a `.`, so in D1 `.card` is a class. The head-order fix moves these classes to the front here.
   If a `.` is then still read as part of a `data-` name that Maud ended before it, because an
   error in the head keeps its order, the template is not converted, with that reason.
2. **Write the path**: whatever stands before `html!` or `html_lazy!` becomes `locksley::`; a
   leading `::` stays. The same for the nested templates that are converted.
3. **Fix**: the loop of `check --fix` on this template, with the lints that `locksley.toml` turns on
   and the fixes of 3.4.
4. **Put it back** in place of the call. At the end, the converted calls of a file are formatted
   together, also those that no fix changed. A template that the formatter leaves alone (tabs) is
   reported.

### 3.4 New fixes

In `syntax/src/check.rs`, on the errors that exist:

| Error on | Fix | Also in `check --fix` |
|---|---|---|
| `id="x"`, `class="a b"`, all names checkable | `#x`, `.a.b`, moved to the front of the head | yes |
| `for="x"`, `aria-labelledby="a b"`, all names checkable | `for=#x`, `aria-labelledby=(#a #b)` | yes |
| the same with a name outside the rule | that name quoted: `."w-1/2"`, `for=# "X"` | no |
| `class={ .. }`, `id={ .. }` | `.{ .. }`, `#{ .. }`, the block as it was, moved to the front | no |
| `.Foo`, `.md:flex`, `#Bar` | `."Foo"`, `."md:flex"`, `# "Bar"` | no |
| a class that rustc does not lex (`class="col-2__e"`, 0027) | `.(class::COL_2··E)` | yes |
| unknown `data-*` name without a "did you mean" | `"data-theme"` | no |

- `Fix` gets `unchecked: bool` for the rows with "no": the fix writes names that nothing
  checks. `check` drops these, because there the name may be a typo (`.bookList`). `migrate`
  applies them, because Maud never checked the name, and lists the quoted names, each once.
- The fix of a literal `id` or `class` rewrites the head in one step (`check/reorder.rs`). Two
  steps would turn `aria-labelledby="a" id="b"` into `aria-labelledby=#a #b`, which reads as a
  forgotten list.
- No fix: an empty value, an id with whitespace, a literal suffix, or a head with another class
  (id), as `.x` or as a second attribute in any form and case. Maud writes two attributes, the
  browser takes the first, and moving one could change which.
- A block is never split into names: whether a splice in it is a whole name depends on the spaces
  around it. Kept whole, it renders the same bytes, unless the order in which code runs shows
  (C32, reported). What is inside stays unchecked, and with `strict-values` `#{ .. }` does not
  compile, as no computed text id does there.
- The names are written with spaces between them, which the formatter removes where it can:
  `.mt-4."w-1/2"` does not lex (`4.` is a number).
- A name is written bare only if `names::is_bare` allows it, else quoted: it meets the naming
  rule, rustc lexes it, and it does not end in `-`. The lints ask the same function, so a change
  of the rule (#123) moves names between the fixes by itself.
- An item after a named attribute gets no fix of its own: the order comes first (C14).
- No fix either: an id reference in a head with two ids (`=#a #b #c` would read as a list), an
  unknown `data-*` name written with a space before its `.` (a class was meant), or one whose value
  only Datastar attributes take.

### 3.5 The report

Errors and lints as in `check`, for the converted templates only. With `--write`, positions are
those in the new file, otherwise the line of the call that was read. Then what only this moment
can tell:

```text
note: `.card` after `data-indicator:busy` is a class in Maud, and is written as one:
      src/books.rs:12
warning: renders differently: Maud escapes text in `script` (`&lt;`), Locksley does not
  --> src/books.rs:31:18
   = help: check that the script is what you want
   = help: see https://balduinlandolt.github.io/locksley/reference/coming-from-maud.html#same-code-other-html
note: renders differently for some values, see https://..
    a computed URL with another scheme or with whitespace first gives `about:invalid#locksley`:
      src/books.rs:14, 22
    a type with `ToHtml` and `Display` gives its `Display` text in an attribute:
      src/books.rs:14, 19
note: the code in a moved block runs earlier, which renders differently if it and the
      attributes it passes use the same changing state, such as a counter, see https://..
    `.{ .. }` before `title`:
      src/books.rs:16
note: quoted names, which nothing checks:
    `."Wide"` src/books.rs:13
note: the call is an argument of `slot!`, which may tell `html!` and `locksley::html!` apart:
      src/books.rs:40

2 templates converted, 1 not; 0 errors, 1 warning
note: this needs Maud 0.28 and locksley's feature `maud`: without them a type that has Maud's
      `ToHtml` and `Display` renders its `Display` text, without an error
```

- **Warnings**, where the syntax shows it: D2 for literals with `&`, `<`, `>` or `"`; D3 for a
  literal newline that can be the first text to be rendered, through control flow, blocks and
  empty literals; D4 for literals with `&` or `<` and for every computed value but a template; D5; and a word
  glued to a string (`"x"required`), next to its error. D1 is repaired, with a note: it shows a
  line where the template was Locksley's after all, since there `.card` belonged to the
  attribute. Names count in any case.
- **The note on values**, once per run with all its lines: D3 with a splice as the first text, D6
  and D7 for computed values, optional ones (`[x]`) and blocks included, D6 for a literal in control
  flow, and D9. A constant (`.(class::X)`) is no computed value.
- **Moved blocks**: a block that is written before an attribute with code (a splice, a condition,
  control flow) that ran first in Maud, with the names of those attributes. A constant is no code.
- **The enclosing macros** other than Maud's and Locksley's are named, for nested templates too,
  since it gets the call as tokens and a `macro_rules!` can match on `html!`. No list of harmless
  ones: it is one line.
- **The last line** is printed whenever something was converted, since nothing else shows a missing feature (D8).
- Left to rustc: missing constants (it names `class::X`, `id::X`), values of the wrong type in
  `script`, `for=(string)`, `Html` in an attribute, Datastar values from the app's helpers.
- Harmless and not reported: `class` and `id` come before the other attributes, `Class=` is
  written in lower case, and extra spaces in a list of classes or ids are gone.

### 3.6 The book

- **`how-to/move-from-maud.md`**, for work by hand and with the tool:
  - Setup: Maud 0.28 (an app on 0.27 upgrades first: `Render` is `ToHtml`, `PreEscaped(x)` is
    `Html::from_already_escaped(x)`), `locksley` with the feature `maud`, `class` and `id`
    modules. An app with
    Datastar can start without the feature `datastar`.
  - One template at a time: `.into()`, or `locksley::Html` as the function's return type.
  - A file whose templates are all converted: `use maud::{Markup, html};` becomes
    `use locksley::{Html as Markup, html};` and the calls get short. Only if no other module and
    no macro uses the import: delete it first, run `cargo check --all-targets` with the app's
    features, then write the new one, since a renamed import changes whose templates those are
    without an error.
  - The end: first the app's `impl maud::ToHtml`, last the feature `maud`. In the other order D8
    comes back without an error for the app's own types: they render their `Display` text again
    (0025). It also comes back for types of other crates (`serde_json::Value`
    with Maud's feature `json`: write `(json(&value))`; components of a crate that uses Maud: keep
    the feature). Nothing reports these; the page says how to look for them.
- **`reference/coming-from-maud.md`** gets the section "Same code, other HTML": the table of
  section 2, with the repair for each. It is the only copy; the how-to and the report link it.

## 4. Where each rule lives

- Whose macro a call is: `syntax/src/find.rs`, one function for all commands.
- Maud's reading of a name: a switch in `parse::html_name`, no second parser.
- The new fixes: next to their errors in `syntax/src/check.rs`.
- The blocks that run earlier: `cli/src/migrate/order.rs`.
- What renders differently: `cli/src/migrate/differences.rs`, asking `names::TextContext`,
  `drops_leading_newline` and `value_rule`; no table of names of its own.
- Selection, output: `cli/src/migrate.rs`; the loop and the finding format are shared with
  `check`.

## 5. Tests

- `syntax/tests/check.rs`: each fix, each "no fix", `unchecked`. `cli/tests/check.rs`: `check
  --fix` applies no unchecked fix. `find.rs`: its tests of `use` as `Maud`, `Locksley` or
  `Unknown`, also for nested templates.
- `cli/tests/migrate.rs` with a corpus `cli/tests/migrate/`: hand-written Maud files, the
  expected files, stdout and reports (blessed). A case for each rule of 3.2, for each row of 3.4,
  for each message of 3.5, for two templates in one line, for two lines of one file, and for an
  outer template with a converted one inside. Properties: a second run converts nothing; without
  `--write` no file changes; stdout is what `--write` puts into the file.
- **The same HTML**, in `generated-tests/` (new dev-dependencies: `maud`, the feature `maud`; it
  has html5ever already), without `strict-values`. The corpus has two files of small functions
  that return `String`, so they compile before and after: `same.rs` over a systematic list of
  forms of classes, ids, attributes and text, with conditions on and off, and `differs.rs` with
  one difference per function (D2 to D7, D9, D10). The test includes inputs and expected files by path and
  compares the trees that html5ever builds, with classes as sets; a `td` stands in a `table`, or
  the parser drops it. Every function of `same.rs` must be equal; every one of `differs.rs` must
  differ and have its line in the blessed report. D1 with only the path replaced must differ too,
  which shows that a lost class is seen.
- These files are converted with `--datastar`, since that crate always has the feature. Without it
  `data-*` names are not quoted and their values not checked; the blessed files cover that, and
  nothing compiles them.
- Acceptance, by hand, on both existing apps of section 2, all files with `--write`. Expected
  without `datastar`: every template converted or listed with its reason, no error left in the
  first app and about 7 in the second, the rest of each file unchanged. With
  `--datastar` on the second: those, the 61 string values and the 1 other. The results go into the
  decision record, without names; no code of the apps goes into the corpus.

## 6. Commits

Each passes `just check-all`. Commit 3 needs the fix of D8 (#122), which is its own PR.

0. `fix(syntax): keep a class behind a data- name apart from it` (C14).

1. `feat(syntax)!: fixes for literal ids, classes and id references`. Breaking: `Fix` gets a
   field. Done when: every row of 3.4 has a test, and `check --fix` applies only the checked ones.
2. `feat(syntax)!: find Maud's templates and read their names`. Breaking: `Invocation` gets a
   field. Done when: the tests of `use` pass three-way, and `parse_maud` gives
   `data-indicator:busy .card` and `data-a__b ."card"` a class.
3. `feat(cli): locksley migrate`. Done when: section 5 passes.
4. `docs: decisions and docs for migrate`: the two pages, `reference/checking.md` (also its
   sentence on a bare `html!` inside a template, and the one in 0021),
   `cli/README.md`, ARCHITECTURE.md (code map; `check --fix` never writes an unchecked name),
   ROADMAP, the next free decision record; the acceptance run is recorded, the plan deleted.

## 7. Complexity

[0019](../decisions/0019-complexity.md), the questions answered "yes":

- **3 (a mode)**: a new command with one flag of its own. It is the one moment when something
  knows that the template is Maud's: only then is `.card` in D1 a class, and only then can the
  differences be named. No new test run; what that leaves out is in section 5.
- **4 (a copy)**: finding the first text of `pre` and `textarea` (D3) repeats what the code
  generation does (0016). "The same HTML" notices a difference.
- **4 (a rule in two places)**: "no fix for a class or id behind a named attribute" (C14) stands in
  the check and in the lints, which walk the head on their own; the lint has a keep-in-sync note.
- **4 (a rule in two places)**: the order "classes, id, named attributes" of the code generation
  stands in `order.rs` too (C32), with a keep-in-sync note. "Every difference is reported" in
  `generated-tests` notices a change.
- **6 (no real template needs it)**: the note on moved blocks (C32). No head in the three apps can
  differ. It stays, because the difference would be silent.
- **6 (no real template needs it)**: Maud's macros under another name (C22, C23) are followed only
  to say that they are not converted. Neither app has one. Without it `migrate src` would pass over
  them and say that nothing is left.
- **6 (a heuristic)**: a `data-*` name is quoted unless there is a "did you mean", so a typo can be
  quoted; hence the list of quoted names.
- **6 (no real template needs it)**: the warnings D2, D4 and D5. A search found none in either app. They stay,
  because they are the silent cases. D3 is real: the second app writes a `"\n"` first in a
  `textarea` to make up for the one that the browser drops.

## 8. Risks

- **Two apps for calibration**, a third only for the acceptance run. The corpus covers the
  other forms from Maud's grammar.
- **`check --fix` on Maud templates that it takes for Locksley's** (a prelude) now also writes
  `for=#x`, which Maud rejects: a compile error, not a silent change.
- **One bad fix blocks the others of its file** in `check --fix` (`Fixed::apply` drops a round
  that adds an error). Commit 1 tests each fix together with the others in one head.
- **A difference nobody knows of.** Section 2 comes from comparing both code generators and about
  80 forms rendered with both; `same.rs` keeps that list.

## 9. Questions

- **Q1. Part of 0.1?** Answered by the user: yes, as much as makes sense.
- **Q9. A whole workspace at once?** Answered by the user: no, template by template, and not in
  place by default.
- **Q4. `--write` and a template with errors left.** Answered by the user: A. (A) It is written, and
  the errors are in the report and in `cargo check`. (B) It stays as it was. What
  is left (`data-show="$open"` with `datastar`) can only be repaired in the Locksley form, and
  without `--write` everything can be seen first.
- **Q5. Do the new fixes run in `check --fix` too?** Answered by the user: those that
  write checked names, yes; those that write quoted names, no.
- **Q6. `TODO` comments** (the issue asks for them). Answered by the user: A. (A) Report
  only. (B) Comments. What is left is a compile error at its place; only the "renders
  differently" warnings are not repeated, and with one template at a time they are read.
- Q2 (undeclared ids), Q3 (generating `class`), Q7 (`use crate::class;`) and Q8 (an app's prelude)
  are gone: rustc names what is missing, and a line names a template from a prelude.

## Decision log

Owner calls, open to a veto. **[A]** marks what a template author sees. The numbers are referred to
above.

Complexity ([0019](../decisions/0019-complexity.md)): "yes" to 3, 4 (three times) and 6 (four times),
with the reasons in section 7.

The command (commit 3):

- C1 **[A]**: the unit is one macro call, always written with the path (the user's direction).
- C3 **[A]**: naming a line is the user's word that the template is Maud's; a path takes only what is
  visibly Maud's and lists the rest.
- C4 **[A]**: stdout has the templates, stderr the report; no diff output, no `--format json`.
- C5 **[A]**: `.into()` is not written; rustc suggests it where it is needed.
- C7 **[A]**: what depends on a value is one note per run with its lines, not a warning at each place.
- C8: a quoted Datastar name (`"data-show"="$open"`) stays unchecked without a message, as in
  `check`.
- C9: Maud's version and the feature are not read from `Cargo.lock` or `Cargo.toml` (0021); the
  last lines of the report name them.
- C10: no tool for the end of the migration. What stays silent there (D8 for the types that still have Maud's `ToHtml`, the app's own or of other crates)
  is on the page.
- C11 **[A]**: a template inside another macro's arguments is converted, and all macros around it are
  named, not refused: `format!` and `vec!` are the usual ones.
- C12: a line takes the templates that start in it, no nearest one: a stale line number is
  nearly always an error, not another template.
- C19: a call is converted in the text of its file, not as a source of its own: the lints see the
  names in scope, the `use`s and the suppression comments. While the fixes run, the calls that are
  converted are written `maud::html!`, which tells them from Locksley's nested in them.
- C20: the time grows with the code outside the template, so the bodies of other functions and
  templates are left out (a function sees no name of another one). With C30, the second app takes 18
  seconds instead of 71, with the same result. A file with 200 templates takes 3 seconds.
- C22: a new name of Maud's macro (`use maud::html as markup`) has the scope of its `use`, read by
  the same reader of imports as `html` itself.
- C23 **[A]**: a call in a renamed macro can be converted by its own line; one in a template in a
  `macro_rules!` cannot.
- C24 **[A]**: errors in a template of Locksley's that stays, nested in a converted one, are not
  reported.
- C25 **[A]**: D9 was found by the test of "the same HTML" and is one more note on values.
- C26 **[A]**: a comment inside a call's path (`maud::/* x */html!`) is a reason not to convert.
- C27 **[A]**: the converted calls of a file are formatted together in the new text, since two in one
  line depend on each other. A template of Locksley's around a converted one, or after it in its
  line, is not touched, so `locksley fmt` can still change it. One nested in a converted one is Rust
  code, which the formatter leaves alone. The book says both.
- C29: a refused call inside a converted template is reported with the line of that template, since
  the order of the nested ones can change.
- C30: the fixes run until none is left, then the result is formatted once. Doing both in turns until
  nothing changes gave no other result, on both apps and on heads made for it.

The fixes (commits 0 and 1):

- C6 **[A]**: `Fix::unchecked` separates the quoting fixes; `check --fix` never applies them.
- C13 **[A]**: `class={ .. }` and `id={ .. }` become `.{ .. }` and `#{ .. }`, the block kept whole, in
  `migrate` only (3.4). An earlier version gave them no fix, since a splice need not be a whole
  name; that matters only for splitting the block. The report does not list the names inside.
- C32: the code in a moved block runs before that of the named attributes, and `class` before `id`,
  where Maud keeps the order of the source. The HTML changes if both sides use the same changing
  state, such as a counter, so the report names each such head (3.5) and the book page gets a line.
  It compares the order in which the attributes of each element run code before and after
  (`cli/src/migrate/order.rs`), so it needs no second copy of the rules for a fix. A head whose other
  attributes run no code gets no note. The second app has 4 such heads, none of which can differ; the
  others have none.
- C31 **[A]**: three forms with a safe fix get none, since they are rare in the three apps and their
  errors say what to write: a partly quoted Datastar name such as `data-on:"click__debounce.500ms"`
  (2, first app), upper case in a name such as `data-Show` (1, first app), and `=""` on a Datastar
  attribute without a value (1, second app).
- C14 **[A]**: `data-bind:form ."c"` must not become `data-bind:form .c`, one name. Reviewers found it
  for the new fixes; the released lints did it too where the ids of the head are ambiguous, so that
  is a commit of its own, before commit 1.
- C15 **[A]**: a mixed name that is checkable as a whole (`."a"-b`) is written bare, and its help says
  so.
- C21 **[A]**: `Kind::written` in `check.rs` is the one place that chooses between bare, the splice of
  the constant (a class that does not lex, 0027) and quoted. `.a_b` and `.card__title` are
  checked names here because `names::is_bare` is the one from 0027.

Finding templates (commit 2):

- C2: the fix of D8 is a change of its own, before this one (#122): it was wrong without any tool.
- C16: `find` stays as it is, for `fmt`, `check` and `list`; `find_with_maud` finds Maud's calls
  too. `nested` matches what the search that found its template matches.
- C18: not seen, and accepted: `use locksley as maud`, `use maud::html_lazy as html` (converted to
  `locksley::html!`, whose type rustc rejects), a `cfg` inside `cfg_attr`, and a renamed macro
  behind a path (`crate::m!`).
- C28: the app's own `macro_rules! html` counts only for `migrate`. The other commands do not know
  where it starts to hold, and leave out what a `use` binds to Maud's, as before.

Reviews:

- The plan: 0 criticals after the rewrite; about 220 forms rendered with both libraries, no
  difference beyond section 2. An earlier plan (switching files, imports and types; four rounds with
  12 criticals) was dropped.
- Commit 1: three rounds (1, 1, 0 criticals). Commit 2: one round (1, a wrong test). Commit 3: two
  rounds (3, 0). Whole branch: 0 criticals. Blocks (C13): 0, with 12,300 generated functions
  rendered with both libraries. The note on them (C32): 0, with 20,000 heads whose code logs its
  order. All real findings are taken in, except the accepted ones
  here and in C18.
- Accepted: D2 can be reported in a template nested in `svg`; a line with a call of each library says
  nothing of Locksley's; equal findings of one template are printed for each place, without
  `--write` with the same line; `line!()` in a splice changes when lines move, unreported.
- Generated input: about 12,000 functions rendered the same with both crates or were reported;
  60,000 heads kept their classes, ids and attributes; `find` equals the old one on 400,000 files;
  `parse_maud` read 7 million heads as Maud does.
- Acceptance run. In all three apps no template is refused, `fmt --check` passes and a second run
  converts nothing:

  | | First app | Second app | Third app |
  |---|---|---|---|
  | Outer templates converted | 154 | 1058 | 560 |
  | Errors left without `datastar` | 0 | 7 | 0 |
  | Errors left with `datastar` | 7 | 69 | 10 |
  | Time | 2 s | 20 s | 6 s |

  The third app (897 files, Maud 0.27, Datastar) was not used for the design. Text outside its calls
  is unchanged; it was not compiled. Its 10 errors are strings that hold JavaScript.
