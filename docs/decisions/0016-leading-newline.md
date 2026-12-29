# 0016. A line break at the start of `textarea` and `pre` is kept

Status: accepted (2026-12-29)

## Context

The HTML parser drops a line break directly after the start tags `<textarea>`, `<pre>` and
`<listing>` ([HTML Standard](https://html.spec.whatwg.org/multipage/parsing.html#parsing-main-inbody)).
Locksley, like Maud, wrote the content as it is, so `textarea { (text) }` lost a leading line
break of `text`, and a form lost another one each time it was rendered and submitted (issue
#84). Chromium and Firefox both do this, for a page and for `innerHTML`.

## Decision

- **One more newline, only when needed.** When the content of one of these elements starts
  with a line break, a `\n` is written in front of it, and the parser drops that one. All
  other output stays the same, so snapshots and the output shared with Maud do not change.
- **Decided at compile time where a literal comes first**, so a template of only literals
  stays a constant. Otherwise it costs one length read and one byte compare per element when
  rendering, and moving the content by one byte when a newline goes in.
- **`\r\n` and `\r` count as a line break**: the parser normalizes them to `\n` first, and
  browsers submit `\r\n`.
- **`svg` and `math`**: a `textarea` there is an SVG or MathML element and keeps its line
  break, so it gets none. A `pre` or `listing` ends the `svg` or `math` and is treated as
  elsewhere.
- **A breaking change**, although no template stops compiling: rendered output changes.
- Rejected: always writing the newline. It needs no check when rendering, but changes the
  output of every `pre` and `textarea`.
- Rejected: only documenting the loss.

## Consequences

- A template that wrote `"\n"` first to make up for the loss, or starts a `pre` literal with a
  line break for the layout of the source, shows one more line break.
- `&#10;` at the start of an `Html` value the app vouches for is still dropped. Escaping never
  writes it.
- The macro approximates what the parser reads as SVG or MathML (0015). A line break is still
  lost in a `textarea` that the template writes in an `svg` or `math` and the parser reads as
  HTML: in `mi` and the like, and in or after a `div`, a `pre` or another tag that ends the
  `svg`. One too many shows for a `textarea` template spliced into an `svg`, and for an element
  written inside a `textarea`, which is text to the parser.
- The check has two copies: `Builder::before_text` in `macros/src/generate.rs` (literals) and
  `macro_private::keep_leading_newline` in `locksley/src/lib.rs` (rendered values).
