# 0025. A splice renders Maud's `ToHtml` before `Display`

Status: accepted (2026-12-30)

## Context

The feature `maud` lets an app convert its Maud templates one at a time
([0001](0001-design-baseline.md)). A splice took Locksley's `ToHtml` or else `Display`, so a type
with Maud's `ToHtml` and `Display` rendered its `Display` text in a converted template: other HTML
than before, without an error (#122). The macro that chooses the trait, copied from Maud, also
imported a hidden module around the app's expression, whose names shadowed the app's:
`(Step::One)` did not compile.

## Decision

- **With the feature `maud`, a splice in an element body or in `srcdoc` tries Locksley's `ToHtml`,
  then Maud's, then `Display`.** As in Maud, what the compiler knows about the type decides: a generic
  value with only the bound `Display` renders its text.
- **Other attributes take `Display` only** ([0011](0011-value-checks.md)). Rejected: Maud's
  `ToHtml` there, as Maud has it. Not even Locksley's own counts, because markup can hold quotes.
- **`script` and `style` keep their list of types** ([0015](0015-raw-text.md)). `maud::html_lazy!`
  is not on it, since no template needs it.
- **`HtmlLazy` has Maud's `ToHtml`**, like `Html`, so a converted `html_lazy!` fits into a Maud
  template.
- **The generated code brings no name into the scope of the app's expression.**

What it costs ([0019](0019-complexity.md)): the feature changes what a type with Maud's `ToHtml` and
`Display` renders, for the whole build, since Cargo unifies features. Without that, converting a
template silently changes the HTML in element bodies.

## Consequences

- An app that relied on the `Display` text with the feature on writes `(x.to_string())`.
- In a Maud template, a type with Locksley's `ToHtml` and `Display` renders its `Display` text.
  Maud's macro decides there, so only the book can say it.
- In an attribute, a type whose Maud `ToHtml` and `Display` differ still renders other text after
  the conversion, without an error (0011).
- When an app removes the feature, a type that still has Maud's `ToHtml` and `Display`, its own or
  one of another crate, goes back to its `Display` text, without an error.
- `.to_html()` on an `HtmlLazy` is ambiguous where both traits are in scope, as on an `Html`.
