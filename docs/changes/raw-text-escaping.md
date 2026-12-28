# Values in `script` and `style` say what they are

Status: decisions

Issue: [#7](https://github.com/BalduinLandolt/locksley/issues/7). Builds on
[0011](../decisions/0011-value-checks.md) ("Not rules": context escaping is a later item)
and [0002](../decisions/0002-strictness-rule.md). The question was Q12 and section 1 ("Raw
text elements") of the value-checks plan (`git show 9c64dc1^:docs/changes/value-checks.md`).

**Scope change** (user, 2026-12-28): the issue asks for spliced text to be escaped for raw
text. That was built first (commit c0ec51c): any string went in as code, so
`script { "let x = \"" (name) "\";" }` became injectable. The user's direction: help
developers make the right choice; not every danger can be prevented; dangerous but legal
forms can be lints; and an explicit `Trusted(..)` for convenience.

## Summary

- Directly inside `script` and `style` a string, another `Display` value or a custom
  `ToHtml` value does not compile. Numbers, booleans and nested templates do.
- `locksley::json(&value)` writes data as JSON (feature `json`, implied by `datastar`).
- `locksley::Trusted(text)` writes JavaScript, JSON or CSS the author vouches for.
- Literals are written as they are: `style { ".a > b {}" }` no longer renders `&gt;`.
- Breaking: splices of strings there stop compiling, and such literals render differently.

```rust
script type="application/json" { (json(&book)) }
script { "let title = " (json(&book.title)) ";" }
script { (Trusted(include_str!("app.js"))) }
style { (Trusted(THEME_CSS)) ".cover { width: " (width) "px }" }
script type="text/template" { p { (title) } }
```

## 1. What the HTML parser does

- `style` ends only at `</style`, `script` at `</script`. In both no entity is decoded.
- In a `script`, `<!--` followed by `<script` (without `-->` between) makes the next
  `</script>` not end the element.
- Inside `svg` and `math` (foreign content) `script` and `style` are ordinary elements:
  entities are decoded, tags are read. In some of their elements HTML rules apply again.
- With scripting on, `noscript` is text up to `</noscript`, also inside a `style` in it.

## 2. The rules

**Context.** `names::TextContext`, `Copy`, is the one place that decides by element name
(ASCII-case-insensitive). `context.inside(name)` is the context of the body of `name`:

| `name` | Result |
|---|---|
| `script`, `style` | raw text of that element; `foreign` as before |
| `svg`, `math` | HTML text, `foreign` on |
| `foreignObject`, `desc`, `title` | HTML text, `foreign` off |
| any other | HTML text, `foreign` as before |

Both the check pass and codegen walk with it. An element nested in a `script` is HTML text
again, as in `script type="text/template" { p { (x) } }`. Not covered: an HTML element such
as `div` directly in an `svg`, which ends the `svg` for the parser (invalid HTML), and the
elements of `math` in which HTML rules apply (`mtext`, ...): a `script` or `style` there is
written escaped.

**Values directly in a raw text element** go through the trait
`macro_private::RawTextValue<E>` with `E` = `Script` or `Style`:

| Value | `script` | `style` | Written |
|---|---|---|---|
| all integer types, `f32`, `f64`, `bool` | yes | yes | `Display` |
| `Html`, `HtmlLazy`, `maud::Html` | yes | yes | unchanged |
| `Trusted<T>`, `T: AsRef<str>` | yes | yes | section 3 |
| `Json` | yes | no | section 4 |
| `&T`, `&mut T`, `Box<T>`, `Arc<T>` of these | as `T` | as `T` | |

Everything else is this error, at the splice:

```
error[E0277]: `str` cannot be spliced directly into `script` or `style`
   = note: data, in a `script` only: `(locksley::json(&value))`, without quotes around it (feature `json`)
   = note: JavaScript or CSS you vouch for: `(locksley::Trusted(text))`
   = note: text for people: in a nested element or template, `(html! { (text) })`
```

**Literals** are written as they are. The check rejects, ASCII-case-insensitively:

```
error: `</script` can end the element
  help: in a JavaScript, JSON or CSS string write `<\/script` (`"<\\/script"` in a plain Rust string)
error: `<!--` in a `script` can hide its end tag
  help: in a JavaScript or JSON string write `<\u0021--` (`"<\\u0021--"` in a plain Rust string)
```

- `</script`, `</style` and `</noscript` in both elements;
- `<!--` and `<script` in `script` (help for the latter: `<\u0073cript`). Together they hide
  the end tag, and the other half may be in a `Trusted` file.

One literal at a time: a tag split over two literals is the author's own doing.

**In foreign content** the same values are accepted, but text is written HTML-escaped,
since the parser decodes it: literals and `Trusted`, both without the check or the rewriting
of section 3, which the escape makes unnecessary. `Html` is unchanged there too. The trait's
one method takes `foreign: bool`.

## 3. `Trusted`

`pub struct Trusted<T>(pub T)`, in the crate root. It says "this text is code in the
language of the element". It is accepted only directly in `script` and `style`: it has no
`ToHtml` and no `Display`.

**One concept per context.** `Html::from_already_escaped` says "this text is HTML", and is
a type that templates return and store. `Trusted` says "this text is JS or CSS". Making
`Trusted` valid everywhere would be a second spelling of `from_already_escaped` (against
#48). `Html` stays accepted in a `script`, since a nested template is an `Html` and the type
does not say how it was made; the book shows `Trusted` for code, and
`Html::from_already_escaped` directly in a `script` is on the lint list.

**End tags inside** are neutralised, so an included file cannot break the page. In one pass
over the text (no look at what is around it), ASCII-case-insensitively, keeping the case:

| In the text | Written | Where |
|---|---|---|
| `</script`, `</style`, `</noscript` | `<\/script`, ... | both elements |
| `<script` | `<\u0073cript` (`<\u0053` for `S`) | `script` |

- The text means the same: `\/` is `/` in JSON, JS strings, template literals and regular
  expressions and in CSS strings; `\u0073` is `s` there, and also in a JS identifier
  (`i<scripts.length`). `/</g` is untouched.
- `<!--` stays, so files that begin with it (an old idiom) still run. It hides the end tag
  only with a `<script`, which `Trusted`, `json` and literals do not write.
- Exceptions: code that reads its own source (`String.raw`, `RegExp.source`) sees the
  escape, and a regular expression right after a `<` operator whose text begins with a tag
  name (`a</script/.length`) becomes a syntax error.
- Rejecting instead would need a panic at run time, or a const check that only
  `include_str!` could use.

## 4. `json`

`pub fn json(value: impl Serialize) -> Json` serializes at once with `serde_json` and writes
`<`, `>`, `&` and `'` as `\u003c`, `\u003e`, `\u0026` and `\u0027`. In JSON these occur only
inside strings, so the value is unchanged and valid in JSON and JavaScript. With no `<` and
no `&` it is the same in HTML and in foreign content, and nothing next to it can turn it into
a tag.

- **Panics** if the value's `Serialize` fails (a map with struct keys, a path that is not
  UTF-8). The docs name `serde_json::to_value` for handling the error.
- Limits of JSON as JavaScript, for the docs: a `__proto__` key sets the prototype, and
  integers above 2^53 lose precision. `JSON.parse` of a data island avoids the first.
- `Json` has no `ToHtml` and no `Display`: it is not text for people.
- Not in `style`: JSON escapes are not CSS escapes.

**Feature `json`** = `serde_json` and `serde_core` (already in its tree;
`default-features = false`, for `no_std`). `datastar` implies
it. Cost: one more entry in `just lint-features`, in the docs.rs list and in the book's
feature table; no new nextest run, since the self dev-dependency on `datastar` turns it on in
every test build.

## 5. What goes from c0ec51c

`escape_raw_text` in both `escape.rs` copies, `Output`'s raw text field, `push_template`,
`render_raw_text!`, `raw_text_literal` and the split and seam tests. `escape.rs` and the
integers' `ToHtml` go back to what main has. The runtime no longer needs its own copy of the
element enum. Kept: the element decision (reshaped into `TextContext`), the walk in
`Generator`, the render tests that still apply.

## 6. Tests

- trybuild `compile_fail/raw-text-values.rs`: `&str`, `String`, `char`, a custom `ToHtml`, a
  `Display` type, `json` in a `style`, `Trusted` in a `p` and in an attribute, a string in
  `svg { style }`. `compile_fail/raw-text-literals.rs`: the literal errors, in control
  flow and in upper case. Neither depends on `strict-values`.
- `syntax/tests/check.rs`: the literal check, and that nested elements, foreign content and
  attributes are not checked. `names` unit tests for `TextContext`.
- `locksley/tests/raw_text.rs`: every row of the tables (also `HtmlLazy`, `maud::Html`,
  mixed-case end tags), the `json` panic, references, control flow, literals
  and `const`, nested elements and templates, foreign content, `srcdoc`, `textarea` and
  `title` unchanged.
- Not in the repository: html5ever with random values, and Firefox and Chromium running the
  escapes of sections 2 to 4.

## 7. Docs

Book: a section "`script` and `style`" in `reference/syntax.md`, rows in "Coming from Maud",
the feature table. ARCHITECTURE.md: the value-path invariant (one sentence), the code map.
ROADMAP.md item 3. New record `docs/decisions/0015-raw-text.md`, which says why this
is an error although 0002 makes a new strictness about values a lint first (a string there
is code, as in event handlers); amendment notes in 0002 and in 0011's "Not rules".

## 8. Commits

Fixups and rework commits now; at cleanup the branch becomes:

1. `docs(changes): plan for raw-text-escaping`
2. `feat!: check what goes into script and style` with a `BREAKING CHANGE:` footer
3. `docs: decisions and docs for raw-text-escaping`

## 9. Risks

- An app with strings in `script` or `style` stops compiling. That is the point; each has a
  one-word fix, and the error names it.
- `Trusted(user_text)` is injection. So is `Html::from_already_escaped(user_text)`.

## Questions

- **Q1. `Trusted` and `Html::from_already_escaped`: one or two?** Two contexts, one each
  (section 3).
- **Q2. An end tag in `Trusted`?** Neutralised (section 3).
- **Q3. `json` failing?** Panics. A `Result` in every template would be noise for a case
  derived types hardly reach; writing `null` would hide it.
- **Q4. `Js<K>` in a `script`?** No: `$x` and `@post(..)` are Datastar expressions.
- **Q5. Strings in `svg { style { .. } }`?** Same rule; only the writing differs.
- **Q6. A `Display` bound for `Trusted`?** No, `AsRef<str>`: code is text already, and
  `Trusted(5)` has no meaning.

## Lint list

Compiles, but is probably a mistake (for the `script_style_splice` entry of the CLI plan):

1. A quote directly before or after `(json(..))`: `"let x = \"" (json(&name)) "\""` ends
   the string at once and the value runs as code. Also with `'` or a backtick.
2. `(html! { (name) })` directly in a `script` or `style` with no element in it:
   HTML-escaped text used as code.
3. `(Html::from_already_escaped(..))` directly in a `script` or `style`: `Trusted` is meant,
   and an end tag is not neutralised.
4. `Trusted(..)` of something that is not a literal, a constant, `include_str!` or a macro
   call: `Trusted(format!(..))`, `Trusted(&user.css)`.
5. A `script` whose literals have `<` and a letter (`i<a`) in a template without an `svg`,
   spliced into one: the parser reads a tag there. The CLI cannot see the splice; at most a
   note in the book.
6. `f64` in a `script`: `NaN` is JavaScript, but `inf` is not, and neither is JSON.
   `json(&x)` writes `null`.
7. `Trusted(..)` in `script type="text/template"`: a nested element or `html!` is meant, and
   `</script` in it is rewritten for JavaScript.
8. `script` nested in a `script`, or `style` in a `style`: the inner end tag ends the outer
   element. Visible to the macro when both are in one template, not when the inner one comes
   in a spliced `Html`.

## Decision log

(V): visible to template authors.

1. (V) Scope: from "escape splices" to "values say what they are" (user, 2026-12-28).
2. (V) `json` and the feature `json`, implied by `datastar`: approved by the user
   (2026-12-28). Test matrix: one more clippy run of the library, no more test runs.
   `Trusted(serde_json::to_string(..))` would be safe in plain HTML too, since `Trusted`
   neutralises end tags; what `json` adds is one call instead of two, a value that cannot be
   anything but data, and safety in `svg` and next to quotes in `'..'`.
3. (V) `Trusted` only in `script` and `style`; `Html::from_already_escaped` stays the way to
   vouch for HTML (Q1).
4. (V) `Trusted` neutralises end tags and `<script` instead of rejecting them (Q2).
5. (V) `json` panics when `Serialize` fails (Q3).
6. (V) Literals are verbatim; `</script`, `</style`, `</noscript` and, in a `script`,
   `<!--` and `<script` do not compile.
7. (V) `Js<K>` is not accepted in a `script` (Q4); strings in `svg { style }` are not either
   (Q5).
8. The quote next to `json`, and the other forms of the lint list, compile (user).
9. Plan review: `noscript`, the integration points of `svg` and `math`, `<script` in
   literals and the `foreign` parameter added. Nested `script` in `script` goes to the lint
   list: no real template needs an error for it.
10. (V) Outside `script` and `style`, `Trusted` is nothing: no `ToHtml`, no `Display`, so it
    compiles neither in an element nor in an attribute. JS or CSS there would be shown as
    text (a string does that) or read as HTML (that is `Html::from_already_escaped`), so a
    meaning for it would be a second way to write one of the two. The error in an element is
    rustc's generic "trait bounds were not satisfied" (E0599), as for every type without
    `ToHtml`; a better message would need an impl that exists only to fail.
11. A tag split over two `Trusted` values (`</` and `script>`) is not neutralised, as for two
    literals: both pieces are the author's own.
12. Code review, accepted: `foreignObject`, `desc` and `title` end foreign content in a
    `math` too, where the parser does not know them. Invalid markup, and only literals and
    `Trusted` differ; `json` and numbers are the same in both.

Checked outside the repository (2026-12-28): one page with `json`, `Trusted`, numbers and
literals in `script`, `style`, `noscript`, `svg` and `foreignObject`, run in Firefox 162 and
Chromium 159: every value equal, no injected element, same results in both. html5ever, 200,000
random inputs with scripting on and off: no change of structure, except for tags split over two
`Trusted` values (11).
