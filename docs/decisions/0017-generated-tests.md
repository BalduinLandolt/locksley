# 0017. Property tests on generated input, in a crate of their own

Status: accepted (2026-12-29)

## Context

The tests compared rendered output with strings, example by example, and round trips ran over
templates written by hand. Neither meets the input nobody thought of. Issue #67 asked for
generated input: rendered values checked by an HTML parser, and round trips of templates.

## Decision

- **proptest, without its default features.** Shrinking decides it: failures come out as
  templates of one line. Rejected: a seeded loop, which needs no dependency but leaves
  templates of hundreds of tokens to reduce by hand.
- **An unpublished crate, `generated-tests/`.** trybuild builds its cases with all
  dev-dependencies of `locksley`, so `proptest` and `html5ever` there would slow it down, and
  the generators serve three crates. Published manifests and the MSRV job are unaffected.
- **A fixed seed in `just test` and CI**, so a PR never fails for a case it did not cause.
  `just test-generated` and the monthly workflow take a new seed and print it.
- **256 cases for each property**, 2000 in `just test-generated` (about a minute).
- **A failure becomes an ordinary `#[test]`** with its minimal input. proptest's regression
  files are off: they store seeds, which mean another input once a generator changes.
- **html5ever with `markup5ever_rcdom`** is the HTML parser. The second is published as
  unsupported, for html5ever's own tests; only the module `document` uses it. Rejected: a
  tree of our own on html5ever's `TreeSink`, about 150 lines more.
- **The oracle is a harmless value.** A template is rendered with a placeholder and with the
  hostile value; putting the value in place of the placeholder in the first document must
  give the second one. So nothing ends early, nothing is added and the value arrives
  unchanged.
- **The formatting property repeats some of the formatter's self-check** (tokens, comments,
  whitespace), because it is there to test that check too.
- **The generators leave out a shape only for an open bug**, with a link to its issue.
  Rejected: an `#[ignore]`d test, which nobody runs. None is left out today.

## Consequences

- The first runs found #70, #71, #74, #75, #79, #80 and #84.
- New syntax is not generated until `templates.rs` has it, nor a new value position until
  `output.rs` has it.
- Not covered: literals, which a macro needs at compile time (the two copies of the escape
  function share their tests); parsing with scripting off, so `noscript` is always raw text;
  numbers, `bool`, `Html` and `RawValue` in `script` and `style`; the stated limits of 0015
  and 0016; browsers, which html5ever may differ from.
- That rustc lexes formatted output to the tokens of its source is not checked: it needs rustc
  at test time and a harness of its own (#68).
