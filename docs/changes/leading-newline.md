# leading-newline

Status: decisions

Issue: #84. Builds on [0015](../decisions/0015-raw-text.md) (`TextContext`: what the parser
does with the text at a place in a template).

## Summary

- The HTML parser drops a line break directly after `<textarea>`, `<pre>` and `<listing>`.
  Content that starts with one gets a newline in front, which the parser drops instead:
  `textarea { (text) }` with `text = "\nfoo"` renders `<textarea>\n\nfoo</textarea>`, and the
  page has `\nfoo`.
- All other output stays byte for byte the same.

## What exists today

- `Generator::element` in `macros/src/generate.rs` writes the start tag, the body and the end
  tag into a `Builder`, which merges static text into one string (`tail`) and cuts it at
  each piece of generated code. `Generator::context` is a `names::TextContext`.
- The runtime already measures and rewrites what a value wrote (`url_start`, `url_end`,
  `srcdoc_end` in `macro_private`); every template, lazy ones too, renders into one
  `Output` buffer.
- No test, corpus case or book page renders one of these elements with a leading newline.

## The browsers

The HTML Standard (13.2.6.4.7, "in body") ignores a LF token directly after these start tags.
`\r\n` and `\r` are normalized to `\n` before that, so they are dropped too. In foreign
content, `<pre>` and `<listing>` close the `svg` or `math` and are HTML elements again;
`<textarea>` is not in that list and stays an SVG or MathML element, whose newline is
kept. Chromium and Firefox do all of this, for a parsed page and for `innerHTML`. They also
drop `&#10;`, and keep a newline after a comment.

## Design

- `names::TextContext::drops_leading_newline(self, name)`: whether the parser drops it in the
  element `name` written in this context. `pre` and `listing` anywhere, `textarea` outside
  foreign content, compared ASCII-case-insensitively as in `inside`.
- `Builder` gets the state "at the start of such a body". The first non-empty static text
  decides at compile time: if it starts with `\n` or `\r`, a `\n` goes in front. If
  generated code comes first, the builder writes `let start = url_start(&output);` before it,
  and `element` writes `keep_leading_newline(&mut output, start);` after the body.
- `macro_private::keep_leading_newline(output, start)` inserts a `\n` at `start` if the byte
  there is `\n` or `\r`.
- The body is not wrapped in a block, since `@let` in an element is visible after it. The
  `start` variables of nested elements get numbered names.

## Tests

- `syntax/src/names.rs`: `drops_leading_newline` per element, case and context.
- `locksley/tests/leading_newline.rs`: each element with a literal, a splice, a nested
  template, `Html`, a lazy template, control flow, an empty value first, no newline, two
  newlines, `\r\n`, `\r` (each as a literal and as a value), a body that writes nothing,
  nested elements that are both measured, siblings, a `@let` used after the element, upper
  case, `svg`, `foreignObject` and `math`, a static template, `srcdoc`.
- By hand in both browsers: the rendered output against the original text.

## Docs

`book/src/reference/syntax.md` (Elements), `book/src/reference/coming-from-maud.md`,
ARCHITECTURE.md (invariants), a decision record.

## Commits

1. `fix!: keep a leading newline in textarea and pre`, with the tests and the book. Done
   when `just check-all` passes and both browsers show the original text.
2. Cleanup: `docs: decisions and docs for leading-newline`.

## Risks

The generated tests (another branch) write a literal first in `textarea` because of #84; they
can drop it once both are merged.

A template that worked around the loss by writing `"\n"` first, or that starts a `pre` with a
line break for the layout of the source, shows one more line break.

## Decision log

Q1. When to write the extra newline: only when the content starts with a line break.
   Alternative: always, which needs no check at render time but changes the output of every
   `pre` and `textarea` (snapshots, differences from Maud) and adds one byte to each. Cost of
   the call: nothing where the content starts with literal text; otherwise one length read and
   one byte compare per element, and one insertion that moves the content only if it starts
   with a line break.
Q2. `\r\n` and `\r` count as a line break: the parser normalizes them and drops them.
   Alternative: only `\n`, which loses the line break of a form submitted by a browser (`\r\n`).
Q3. `listing` is included. Alternative: leave out the obsolete element; it costs one word.
Q4. In `svg` and `math`, `pre` and `listing` are treated as elsewhere and `textarea` is
   left alone, as the parser does. Alternative: leave out all three, which loses the
   newline of `pre`.
Q5. The rendered name is compared, case-insensitively. `r#pre` renders `<r#pre>`, another
   element. An element name cannot be spliced.
Q6. Breaking: `!` and a `BREAKING CHANGE:` footer. No template stops compiling, but
   rendered output changes and the workaround above adds a line break.
   Alternative: a plain `fix`.
Q7. `&#10;` at the start of an `Html` value the app vouches for is not handled: escaping
   never writes it. Alternative: compare the entity's spellings as well.
Q8. Accepted gaps, as the approximations of 0015: the newline is still lost for a `textarea`
   that the template writes in an `svg` or `math` but the parser reads as HTML (in `mi` and
   the like, in or after a `div`, `pre` or another tag that ends the `svg`). An extra one shows
   for a `textarea` template spliced into an `svg` (it stays SVG there), and for an element
   written inside a `textarea`, which is text to the parser. Alternative: track the parser's
   breakout tags, for markup nobody has a use for.
D9. The check is written twice, for literals in `Builder::before_text` and for rendered
   values in `macro_private::keep_leading_newline`, with keep-in-sync notes and the same cases
   tested on both. Alternative: check literals when rendering too, which would stop a template
   of only literals from being a constant.
D10. The book says that a `textarea` in `svg` or `math` gets no newline; the gaps of Q8 are only
   in the decision record. Alternative: list them in the book too.
