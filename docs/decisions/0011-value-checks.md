# 0011. Value checks

Status: accepted (2026-12-20; amended 2026-12-24, 2026-12-28)

## Context

Under 0002 Locksley is strict about names and permissive about values. Three value
sinks still let a template turn data into markup or script: markup spliced into an
attribute value is written unescaped and can end the value and add an attribute (an
added `data-on:*` runs whatever the CSP allows); event handler attributes run their
value as script; URL attributes run `javascript:` URLs. A library cannot assume a CSP,
and a typical Datastar CSP allows `'unsafe-eval'`.

## Decision

- **Attribute values are text.** Every splice in a named attribute's value, a class
  splice and an element id (`#(expr)`, `#{ .. }`) renders through `Display`
  (`macro_private::attr_text`, bound `AttributeValue`); markup (`Html`, `HtmlLazy`, a
  type with only `ToHtml`) does not compile there. A type with both renders its
  `Display` text.
- **Ids only produce ids.** An id family's function must return an `Id` (sealed
  `FamilyId`) in templates, `js!` and `id!`; `IdRef` is sealed. This closes the id
  paths that render through `ToHtml`.
- **Names.** A quoted attribute name must be a valid name (no ASCII whitespace, control
  characters, `"`, `'`, `>`, `/`, `=`). Event handler attributes (a table in
  `locksley_syntax::names`: the HTML Standard plus the related specs browsers run as
  handlers) take only a string literal; a splice, option or block does not compile.
  With `datastar`, `data-attr:` keys that are handlers, `srcdoc` or URL attributes do not
  compile: nothing can check a URL built in the browser. The keyless `data-attr=(expr)`
  takes an app-defined `Expression` and is not checked. The quoted name stays the
  unchecked escape hatch everywhere.
- **Bound properties.** With `datastar`, `data-bind` with `__prop` takes only properties from
  `locksley_syntax::datastar::HARMLESS_PROPERTIES`, because Datastar assigns the signal to the
  property (`href`, `srcdoc`, `innerHTML`) unchecked. A property is on the list when any value,
  on any element, runs no code, injects no markup or CSS, loads or navigates to no URL the value
  chooses, does not change where or how a form is sent and weakens no security setting. The list
  is meant to be complete: a harmless property that is missing gets added. Left out are also ids,
  names and classes, and doubtful ones: `textContent` (code on a `script`), `pattern` (a slow
  regular expression hangs the page), `autocomplete` (can fill in personal data), `isMap` (adds
  the click position to the link's URL), `popoverTargetAction`.
  Names are compared after Datastar's conversion to camelCase, which its documentation does not
  mention for `__prop`; it was read from the bundle and confirmed in Firefox and Chromium.
  Any other property, usually a custom element's own, is quoted: `data-bind:tags__prop."sel-tags"`.
  Only the property is unchecked then; the key, the other modifiers and the value stay checked,
  which a whole quoted name gives up. The quoted property ends the name, because Rust reads
  `"x"__event` as one literal with a suffix. A quoted string after a bare `__prop` is its
  property, also across white space (`__prop ."x"`), where it was a misplaced class before: the
  parser does not see white space, and the author quoted it. Rejected: a modifier of Locksley's own
  (`__prop-unchecked`), which looks like Datastar syntax, would not render as written and could
  collide with a later Datastar modifier.
- **URL attributes** (`href`, `src`, `action`, `formaction`, `xlink:href`) take
  `http`, `https`, `mailto`, `tel` or relative URLs. Literals, and blocks of only
  literals, are checked at compile time; every other value is checked when rendered,
  and a rejected scheme renders as `about:invalid#locksley` (as Go's `html/template`).
  Leading whitespace or control characters are rejected, and inner ones only when the
  first of `:/?#` is `:`, the only case where a browser reads a scheme. No URL type.
  With `strict-values`, URL attributes take only literals and typed routes
  (`js::Route`, so literals only without `datastar`; `&R` and `&&R` of a route `R` count).
- **Animated URLs.** On SVG `animate`, `animateTransform` and `set`, a splice, an option
  or a block that holds more than literals does not compile in `values`, `to`, `from` or
  `by` when `attributeName` is a URL attribute, or is itself not a literal (the macro
  cannot know what is animated). A literal `attributeName` is compared without the ASCII
  whitespace around it. Literal values are the author's and stay unchecked, so `values`
  needs no `;`-list parser. With `datastar`, the keys `data-attr:values`, `data-attr:to`,
  `data-attr:from` and `data-attr:by` do not compile under the same condition, and a
  `data-attr:attributename` key counts as an `attributeName` that is not a literal. The
  keyless `data-attr=(expr)` stays the escape hatch. Without `attributeName` nothing is
  animated and nothing is checked. The rule is syntactic and does not depend on
  `strict-values`. SVG lets `animateTransform` animate only transforms and `by` only types
  that support addition, which URLs do not; both are covered all the same, so that the
  rule does not rest on a browser enforcing that. `animateMotion` has no `attributeName`
  and is not covered.
- **`srcdoc`** renders like an element body and is then escaped for the attribute: text
  is escaped twice, `Html` once.
- **Not rules:** `style` (any text); quoted Datastar names (the escape hatch, a later
  lint); the CSP nonce (dropped); splices inside `script` and `style`
  (decided in [0015](0015-raw-text.md)).

## Consequences

- The scheme rule has two copies, `locksley_syntax::url::is_allowed_url` and
  `locksley::macro_private::url_allowed` (the runtime never depends on the syntax
  crate), kept in sync and tested against one case table.
- An existing app compiles unchanged unless it splices markup into an attribute value
  or an id, sets a URL attribute with a `data-attr:` key, binds a property that is not on the
  list, sets an animated value
  against the rule above, or hand-writes id family functions that do not return an `Id`; it
  renders byte-identically unless it renders a URL with a rejected scheme or splices a
  type whose `Display` and `ToHtml` differ.
- The handler table is maintained by hand; a name it misses is unchecked.
- The list of harmless properties is maintained by hand too, but a name it misses is an error
  with a way out. The book lists the properties as well, and a test compares the two.
- The lints this design leans on (`inline_handler`, `url_from_string`,
  `quoted_datastar_name`) are lints of `locksley check`.
