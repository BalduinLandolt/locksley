# 0015. Values in `script` and `style` say what they are

Status: accepted (2026-12-28; amended 2026-12-30: `json` in `js!`)

## Context

Browsers decode no entities in `script` and `style`. Locksley, like Maud, HTML-escaped the
text there, which broke JSON, most JavaScript and CSS with `>`; authors worked around it with
`Html::from_already_escaped`. The planned fix (issue #7) was to escape only what ends the
element. Built that way, any string went in as code: `script { "let x = \"" (name) "\";" }`,
safe until then because `"` became `&quot;`, turned into an injection. (Between single quotes,
unquoted, or in a `style`, a string was one already.)

## Decision

- **Directly inside `script` and `style` a value says what it is.** Numbers, `bool`,
  `locksley::json(&value)` (`script` only), `locksley::Trusted(code)` and `Html` or nested
  templates compile. A string, another `Display` value or a custom `ToHtml` type does not.
  This is an error, not a lint as 0002 has it for a new strictness about values: a string
  there runs as code, as in an event handler (0011).
- **`json`** serializes with `serde_json` and writes `<`, `>`, `&`, `'`, `/`, U+2028 and
  U+2029 as JSON escapes, so it is safe whatever is around the element (`svg`, `noscript`)
  and cannot end a JavaScript comment. It cannot end a regular expression literal either,
  but a `[` in it can keep one open past its `/`; the book lists that. It panics if `Serialize`
  fails; the docs name `serde_json::to_value`. It is behind the feature `json`, which
  `datastar` implies. Cost: one more clippy run of the library.
  It is also a `payload` in `js!` ([0022](0022-backend-action-options.md)), with `;` as `\u003b`.
- **`Trusted`** means "this is JavaScript, JSON or CSS" and compiles nowhere else, so there
  is one way to vouch for code and one for HTML (`Html::from_already_escaped`). It takes any
  `AsRef<str>`. `</script`, `</style` and `</noscript` in it get a `\` before the `/`, and in
  a `script`, `<script` is written `<\u0073cript`: the same text in a string, and the same
  name in code. Not every `</`: that would break `s.replace(/</g, x)`. `<!--` stays, since
  it hides an end tag only together with `<script`.
- **Literals** are written as they are. One with such a tag, or with `<!--` in a `script`,
  does not compile.
- **`svg` and `math`** in the same template: the same values, but literals and `Trusted` are
  HTML-escaped, since the parser decodes entities there. `foreignObject`, `desc` and `title`
  are HTML again.
- **`script;` and `style;`** do not compile: they write no end tag, and the rest of the page
  would be code.
- **`Js<K>` is not accepted** in a `script`: Datastar expressions are not JavaScript.
- Rejected: a string as a JSON string literal. Inside the author's own quotes it is an
  injection, serialized JSON would be encoded twice, and CSS has no such form.

## Consequences

- An app that splices strings into `script` or `style` stops compiling there.
- What compiles and is probably a mistake is listed in the book
  (`reference/syntax.md`, "What the compiler does not catch"); the lint
  `script_style_splice` ([0021](0021-cli-check.md)) reports most of it. The
  main one is a quote or a backtick next to `json(..)`, which lets the value run as code.
- A template with a `script` or `style` that another template splices into an `svg` is
  written for HTML: the macro sees one template. Only literals and `Trusted` are affected.
- MathML is approximated. `foreignObject`, `desc` and `title` count as HTML there too, and in
  an `svg` directly in a `math`, although the parser stays in MathML: literals and `Trusted`
  in a `script` or `style` in them are written raw where tags are read. In `mtext`, `mi`,
  `mo`, `mn` and `ms` they are escaped where nothing is decoded. `json` and numbers are the
  same everywhere, and code in MathML has no known use.
- The list of tags has two copies: `RAW_TEXT_TAGS` in `syntax/src/check.rs` (literals) and
  `write_code` in `locksley/src/raw_text.rs` (`Trusted`, without `<!--`).
