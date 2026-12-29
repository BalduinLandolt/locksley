# Generated tests

Status: cleanup

Issue: [#67](https://github.com/BalduinLandolt/locksley/issues/67). Builds on
[0011](../decisions/0011-value-checks.md) (values are text, the URL rule),
[0010](../decisions/0010-formatter-whitespace-only.md) (the formatter changes only
whitespace) and [0014](../decisions/0014-msrv.md).

## Summary

- Property tests on generated input, in a new unpublished crate `generated-tests/`
  (`locksley-generated-tests`), part of `just test` and CI.
- Rendered output: whatever value is spliced into a template, an HTML parser builds the same
  document as for a harmless value, with the value in its place.
- Round trips: parse and print, format, and strings in `js!` values through JSON.
- `just test-generated` runs more cases with a new seed; the monthly workflow runs it.
- Nothing changes for a template author. No library code changes.

## 1. What exists

- `locksley/tests/*.rs`: rendered output compared with strings, example by example.
- `syntax/tests/round_trip.rs`: `print(parse_str(s)) == s` for the corpus and the template
  bodies of the tests and the book. `fmt/tests/corpus.rs`: idempotence and the formatter's
  self-check (`fmt/src/verify.rs`) for the corpus at several widths.
- `locksley/tests/js.rs`: JSON encoding of a few strings.
- No HTML parser in the repository. The branch `raw-text-escaping` (#7) has none either;
  its reviewers used html5ever in throwaway crates.

## 2. The crate

`generated-tests/`, unpublished like `book-tests/`, with an empty library (Cargo wants a
target) and one test binary, `tests/generated/main.rs`:

| Module | Content |
|---|---|
| `document` | the document html5ever builds, and `only_value_differs(value, render)` |
| `strings` | the generator of hostile text |
| `templates` | the generators of template sources |
| `output`, `raw_text`, `json`, `round_trip` | the properties |

All dependencies are dev-dependencies: `proptest`, `html5ever`, `markup5ever_rcdom`,
`serde_json`, `proc-macro2`, and the workspace's crates. The feature `strict-values` forwards to
`locksley`, so `just test` runs the crate with and without it.

## 3. Properties

**Output** (`output`, `raw_text`, `json`). `only_value_differs` renders the template with a placeholder
and with the value and parses both. Replacing the placeholder with the value in every text
and attribute value of the first document must give the second one. So nothing is added or
ended early, and the value arrives unchanged. Two adjustments: the expected value has its
line breaks and NUL changed as the HTML Standard says for its place, and a `srcdoc` value
is parsed as a document of its own.

Positions: element text (also in `title`, `textarea`, `option`, table cells, `svg`,
`template`, control flow, nested `html!` and `html_lazy!`, `display`, next to literals such
as `"<"`); attribute values (splice, option, block, quoted name); classes; ids and id
families; single id references and lists; URL attributes; `srcdoc` (text, markup, blocks,
nested); Datastar values: every value kind with `js!` in place, a `Js` value spliced and as
an option, signals, and the app's `Expression`, `SignalName`, `Signals` and `Route` types.
`raw_text` has the values directly inside `script` and `style`
([0015](../decisions/0015-raw-text.md)): `json` and `Trusted`, also in `svg` and
`noscript`, and escaped text in a page template. There the place holds the written code: JSON
that decodes to the value, or the value with only the escapes `Trusted` needs.

URL attributes: the scheme a browser reads (a few lines after the URL Standard,
independent of `url_allowed`) is `http`, `https`, `mailto` or `tel`, or the attribute holds
`about:invalid#locksley`. A value that starts with an allowed scheme, or one without a `:` before the first `/`, `?` or `#` and without
whitespace or a control character at the start is never replaced.

**JSON** (`json`). A string in `js!` (value, assignment, route, id) and in signals decodes
with `serde_json` to the same string and holds no `;`, both from the `Js` text and from the
attribute after the HTML parser. The selector of `form = #(id)` selects the id, read back
by the rules of CSS Syntax.

**Round trips** (`round_trip`).

- `print(parse_str(s)) == s`, and the tree holds every token, for valid templates (which
  must parse without diagnostics), for broken ones (tokens removed, doubled, replaced) and
  for any tokens with balanced brackets.
- Leftover tokens in the brackets of a markup's Rust code (`a[b c]`) give one error, and the
  templates before and after that markup keep their trees.
- Formatting a valid template at a width from 20 to 119: no problem is reported (a failed
  self-check is one), formatting again changes nothing, and only whitespace differs
  between source and output, and the tree without whitespace, comments and spans is the
  same. The sources are strings in the test; the corpus files are
  not touched.
- U+00A0 or U+3000 between tokens, which `proc-macro2` accepts and rustc does not: the
  formatter reports it and leaves the file unchanged.

## 4. Generators

- **Text**: up to nine pieces from a list (`<`, `>`, `&`, quotes, `</`, `<!--`, halves of
  them, tags, entities, `javascript:` variants, NUL and other control characters, line
  breaks, bidi and zero-width characters, noncharacters, multi-byte text) or any `char`;
  one case in forty repeats them to several thousand characters. The empty string is
  the simplest case, so shrinking reaches it.
- **Templates**: a list of tokens from a grammar of the whole syntax (elements, names,
  ids and families, classes, togglers, every attribute form, control flow, `js!`), and a
  list of gaps between them (nothing, spaces, line breaks, comments in every position). A
  gap that would make two tokens lex as one is a space. Rust code comes from a list.

## 5. Findings on `main`

Reported to the orchestrator; each gets its own issue, and nothing is fixed here. While a
bug is open, the generators avoid its shape with a comment that names the issue; the fix
removes the exclusion.

1. [#70](https://github.com/BalduinLandolt/locksley/issues/70), fixed on `main`:
   `js!{ $open ? #row : #other }` did not parse, the id name took the `:`.
2. [#71](https://github.com/BalduinLandolt/locksley/issues/71), fixed on `main`: the
   formatter failed its self-check on a class ending in a number before a class that is
   quoted, spliced or a block (`p.mt-2 .(x) {}`): `2.(` lexes as a float.
3. [#74](https://github.com/BalduinLandolt/locksley/issues/74) and [#80](https://github.com/BalduinLandolt/locksley/issues/80), fixed on
   `main`: `syn` reads `-2` as one literal, so whitespace and comments between `-` and `2`
   were lost in the tree, in names (`.a--2`) and in values (`p { - 2 }`).
4. [#75](https://github.com/BalduinLandolt/locksley/issues/75), fixed on `main`:
   `(a[b c])`, leftover tokens in `[..]`, lost the whole template instead of recovering.
5. [#79](https://github.com/BalduinLandolt/locksley/issues/79), fixed on `main`: the
   formatter failed its self-check on U+200E and U+200F, which are whitespace to Rust.
6. [#84](https://github.com/BalduinLandolt/locksley/issues/84), fixed on `main`: the HTML
   parser drops a newline at the start of a `textarea` or `pre`, so a value lost it.

## 6. Tests of the tests

Each of these edits to the library makes a property fail with a minimal input of a few
characters: not escaping `"`, `<` or `&`; writing an `aria-*` value unescaped; keeping `;`
in JSON; ignoring control characters in a URL's scheme; rejecting every URL, or every URL
with a scheme; dropping `xlink:href` from the URL attributes; not escaping a digit at the
start of a form's selector; a formatter that drops a comment without its self-check
noticing; `json` that keeps `<` or `/`; `Trusted` that keeps `</script`, `</noscript` or
`<script`, or that escapes every `</`.

## 7. Docs

ARCHITECTURE.md (crates, testing), AGENTS.md (crates, commands), CONTRIBUTING.md (what to
do with a failing case), `deny.toml` and CI comments that name the test crate, a decision
record. The book does not change.

## 8. Commits

1. `docs(changes): plan for generated-tests`
2. `test: check rendered output against an HTML parser`: the crate, `document`, `strings`,
   `output`, `raw_text`, `json`; `just test-generated`; CI's `cargo package` and `just doc` exclude the
   crate. Done when `just check-all` passes and section 6 holds.
3. `test: round trips of generated templates`: `templates`, `round_trip`. Done when
   5000 cases per property pass.
4. `ci: run more generated cases monthly`: a step of the stable leg of `monthly.yml`, whose
   issue text names it.
5. `docs: decisions and docs for generated-tests`: section 7, deletes this file.

## 9. Risks

- `markup5ever_rcdom` is published as unsupported, for html5ever's own tests. It is used
  for tests only, and `document` hides it, so replacing it touches one file.
- html5ever may differ from browsers. It follows the HTML Standard and is Servo's parser;
  browser checks are out of scope.
- A change of the grammar needs a change of `templates`, or new syntax is not generated.

## Questions

- **Q1. proptest or a seeded loop?** proptest. Shrinking decides it: the template that
  showed finding 1 shrank to one line, and `"java\tscript:"` came out as the
  minimal URL. A loop needs no dependency but would leave templates of hundreds of tokens
  to reduce by hand, or need its own shrinking. Without default features (`fork`,
  `timeout`, `bit-set`) proptest adds about ten crates.
- **Q2. A new crate or dev-dependencies of the existing ones?** A new crate. trybuild
  builds its cases with all dev-dependencies of `locksley`, so `proptest` and `html5ever`
  there would slow it down. The generators serve three crates, and published manifests stay
  as they are. The crate has only dev-dependencies, so the MSRV job does not build them.
- **Q3. Fixed or random seed?** Fixed in `just test` and CI: a PR never fails for a case it
  did not cause, and a failure repeats. New cases come from `just test-generated` (new
  seed, printed) and the monthly workflow.
- **Q4. How many cases?** 256 per property, proptest's default. The crate takes 9 s
  on one core and adds under 1 s to the 11 s of `cargo nextest run --workspace` on 16 cores
  (trybuild dominates). `just test-generated` runs 2000.
- **Q5. How is a failure kept?** As an ordinary `#[test]` with the minimal input next to
  the property. proptest's regression files store seeds, which mean another input once
  a generator changes, so they are off.
- **Q6. Which HTML parser?** html5ever 0.40 with `markup5ever_rcdom` for the tree. A tree of
  our own on html5ever's `TreeSink` would be about 150 lines more.
- **Q7. Literals?** Not generated: a macro needs them at compile time. The two copies of
  the escape function share their tests.
- **Q8. A known bug in a property?** The generator leaves out the shape (section 5).
  Rejected: an `#[ignore]`d test, which nobody runs.

## Decision log

All are owner calls; none is visible to template authors.

1. Q1: proptest, without default features: shrinking.
2. Q2: an unpublished crate `generated-tests/`: trybuild and published manifests stay
   unaffected.
3. Q3: fixed seed in `just test` and CI, new seeds in `just test-generated` and monthly.
4. Q4: 256 cases; 2000 in `just test-generated`.
5. Q5: failures become ordinary tests; no regression files.
6. Q6: html5ever with `markup5ever_rcdom`.
7. Q7: literals are not covered.
8. Q8: generators leave out shapes with a known bug and name its issue.
9. Rejected from the plan review: dropping the tree comparison after formatting because the
   formatter's self-check compares tokens. The property is there to test that check.
10. From the code review: the formatting property also compares source and output without
    whitespace, and counts the line comments, because the tree holds no comments.
11. Left out: that rustc lexes formatted output to the same tokens as the source (#78). It
    needs rustc at test time, two runs for each batch, and a harness of its own; it fits
    #68 better.
