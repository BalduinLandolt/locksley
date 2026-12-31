# 0026. `locksley list` and `--strict-html`

Status: accepted (2026-12-30)

## Context

A person or an agent who writes a template needs to know which classes, ids and signals exist,
and searches several modules for them. The macro accepts any element and attribute name, so
`fro="email"` or `dvi` compile ([0002](0002-strictness-rule.md)). Both need the parser, neither
needs a build.

## Decision

- **`locksley list` lists what the syntax shows**: classes, ids and id families, signals and
  Datastar attributes, each with its uses and declarations. It reads files, like `check`
  ([0021](0021-cli-check.md)), and does not resolve names: a use of `#x` counts for each `ids!`
  that declares `x`, and a signal's kind comes from the last segment of its type (`unknown`
  for an alias).
- **It says what it does not know.** The text ends with a note that uses in Rust code, in
  `macro_rules!` and in the values of `class=..` and `id=..` are not counted, and each JSON
  object has `uses_complete: false`: a reader of JSON Lines may see no other line. A file or
  template that can hide a name of the kinds asked for is reported, with exit status 2.
- **Unused names are not reported**: rustc's `dead_code` does that, and `0 uses` proves nothing.
- **Unknown elements and attributes are a lint**, `unknown_element_or_attribute`, `allow` by
  default. `strict_html = true` and `--strict-html` are short for `deny`: the switch is what a
  project looks for, the lint gives levels and suppressions.
- **Standards decide what is known**: the HTML Standard, SVG 2 and WAI-ARIA 1.2, with obsolete
  names, since they are no misspellings. What only browsers or drafts define needs quotes. The
  attributes of custom elements and the content of `math` are not checked.
- **The root of a template accepts HTML and SVG names**, because it can stand in an `svg` of
  its caller. A miss is better than a false report.
- **The tables are text files in the CLI**, converted once from the `wooorm` packages (MIT,
  `NOTICE`) and completed by hand from the standards. The macros do not carry them. Rejected:
  a conversion at build time, which would need Node.
- **`Lint::cli_only` marks the lints that `locksley_syntax::lint` does not run**, so that the
  test of the registry's examples needs no list of exceptions.

## Consequences

- A new attribute is reported until someone adds its line. `just check-html-names`, monthly in
  CI, compares the tables with the current standards and opens an issue when a name is missing.
  It reads the standards, not the packages, which follow them late. It does not see the names
  that come from other documents (RDFa, media capture, CSS shadow parts), nor obsolete ones.
  Rejected as sources: `@mdn/browser-compat-data`, which lacks names of the standards (`type` of
  `input`) and counts proposals as standard, and the definitions in `w3c/webref`, which lack the
  presentation attributes of SVG and give some attributes to the wrong elements.
- Names compare without regard to case, also in SVG, so `viewbox` is accepted.
- A template whose root is a part of a `math` is reported and needs a suppression.
- The kinds of the signal types are a copy of the runtime's; a test compares them.
