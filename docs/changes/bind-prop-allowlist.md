# `data-bind`: an allowlist for `__prop`

Status: cleanup

Issue: #63. Builds on [0002](../decisions/0002-strictness-rule.md) (strict about names,
permissive about values), [0006](../decisions/0006-datastar-in-the-macro.md) (the Datastar
table) and [0011](../decisions/0011-value-checks.md) (value checks, which holds the related
rule for `data-attr:` keys).

## Summary

- `data-bind` with `__prop` takes only properties from an allowlist: properties where any
  value is harmless on every element (`value`, `checked`, `open`, ...).
- Any other property (`href`, `src`, `srcdoc`, `form-action`, `inner-h-t-m-l`) is a compile
  error. Its help points to the list in the book and names the way out, the quoted attribute
  name: `"data-bind:url__prop.href"`.
- Breaking: templates that bind another property stop compiling.

## Verified first

1. **The gap is real.** On 122ef43 with `datastar`, `a data-bind:url__prop.href { "home" }`
   and `div data-bind:url__prop.inner-h-t-m-l {}` compile and render the names unchanged.
   In the 1.0.5 bundle, `bind` reads `f=[...r.get("prop")][0]`, replaces its adapter with
   `ze(Nt(f), ..)`, whose setter is `(n,r)=>{n[e]=r}`, and runs that setter in an effect: the
   signal is assigned to the element property.
2. **Case conversion.** `Nt` runs the tag through `ge` (to kebab-case; it also puts a `-`
   between letters and digits and turns `_` and white space into `-`) and replaces `-x` with
   `X`, for any character `x`. Run with Node on the bundle's own code: `form-action` is
   `formAction`, `inner-h-t-m-l` is `innerHTML`, `a--b` is `a-b`, `-value` is `Value`,
   `x2y` is `x2Y`, `value-` stays `value-`.
3. **No other way to pick a property.** `__prop` without a tag throws
   `BindPropNameMissing` (and is a compile error already). `__event` only names the events
   that read the property back; `__case` only converts the signal key. Without `__prop`,
   `bind` writes `value` or `checked` (property or attribute), or `selected` on options.
   Only the first tag counts, and more than one is a compile error. A repeated `__prop`
   would overwrite the first (`Map.set`), and is a compile error too. `_` in a tag is a
   compile error (`is_tag_name`). `js!` assigns only signals, so `data-ref` and `data-on`
   do not reach a property.
4. **The way out works.** `a "data-bind:url__prop.href" {}` compiles and renders
   `<a data-bind:url__prop.href></a>`.

### In the browser

Run in Firefox 162 (headless) with the 1.0.5 bundle on 2026-12-28. The first four rows are
attributes as Locksley renders them; the others are hand-written HTML.

| Attribute | Result |
|---|---|
| `data-bind:n__prop.value-as-number` | sets `valueAsNumber` (on `input type="date"`, 0 becomes 1970-01-01) |
| `data-bind:url__prop.href`, from the quoted name | attribute name unchanged; `a.href` is the signal |
| `data-bind__prop.href="url2"`, from the quoted name | the same |
| `data-bind:my-html__prop.inner-h-t-m-l` | the signal is parsed as markup |
| `__prop.valueAsNumber`, `__prop.innerHTML` | the parser lowercases them; sets the meaningless properties `valueasnumber`, `innerhtml` |
| `__prop.HREF`, `DATA-BIND:x__PROP.href` | lowercased to `href`; sets the real `href` |
| `__prop.srcDoc` | lowercased; sets the real `srcdoc` |
| `__prop.src-doc` | sets `srcDoc`, which means nothing |
| `data-bind:my-url` | signal `myUrl` |
| `data-bind:myUrl` | signal `myurl` |
| `data-bind:my-key__case.snake`, `.kebab`, `.pascal` | signals `my_key`, `my-key`, `MyKey` |
| `data-bind:myOther__case.camel` | signal `myother`: `__case` cannot bring the capital back |

Datastar's reference ("Attribute Casing", "data-bind") agrees on the case-insensitive
attributes, the camelCase default for signal keys and the four `__case` tags. It does not say
that `__prop` names are converted: it speaks of key suffixes, and its only `__prop` example is
`checked`. The conversion rests on the bundle and this run. The reference names custom elements
as the use of `__prop` and says that the property must not be read-only, which nothing checks.

## What exists

- `syntax/src/datastar.rs`: the row `bind` with the modifier `prop` (`TagRule::Name`,
  `ModifierRole::PropertyName`); `prop` is the only user of both.
- `syntax/src/check/table.rs`: `table_modifiers` calls `table_tags` per modifier;
  `is_valid_name` runs the same code, so no help suggests a name that is an error;
  `uppercase_help` turns `__prop.valueAsNumber` into `__prop.value-as-number`; `kebab_key`.
  This file names no Datastar attribute or modifier (`the_checker_holds_no_datastar_names`).
- Tests: `syntax/tests/datastar_check.rs`, `datastar_table.rs`,
  `locksley/tests/compile_fail_datastar/`.

## Design

`syntax/src/datastar.rs`:

- `pub const HARMLESS_PROPERTIES: &[&str]`, DOM names in camelCase. Its doc states the
  criterion and that the list is meant to grow.
- `pub fn property_name(tag: &str) -> String`, the bundle's `Nt` for the characters a tag
  can have (`[a-z][a-z0-9-]*`).
- `ModifierRole::PropertyName` becomes `PropertyName(PropertyNames)`: the allowed properties
  and the page that lists them, as `KeyCase` holds its tags. The `prop` row holds
  `HARMLESS_PROPERTIES`.

`syntax/src/check/table.rs`: `table_tags` takes the `ModifierSpec`. For `TagRule::Name`
with a single well-formed tag and the role `PropertyName`, it is an error unless the
allowed properties contain `property_name(tag)`.

The criterion: assigning any value, on any element (also `script`, `iframe`, `link`), runs
no code, parses no markup, makes nothing load or navigate to a URL the value chooses, and
does not change where a form is sent. The list is meant to hold every such property; the
constant in `syntax/src/datastar.rs` has it, by group. Why each group is harmless:

- **Values and states of form controls**: what the user can enter or toggle anyway.
  `defaultValue` sets text, also on `textarea` and `output`.
- **Limits, hints and layout of form controls**: numbers, flags and text the browser uses for
  validation, layout and the file picker. A client-side limit is no protection, so losing one
  opens nothing.
- **Text selection**, **`progress` and `meter`**: positions and numbers.
- **`details` and `dialog`**: open or closed, how it closes, and a string only scripts read.
- **Media and `track`**: playback of the source the author chose. `autoplay`, `preload` and
  `default` can start a load, of the author's URL.
- **Images and sizes**: text, numbers and hints about when to load the author's URL.
- **Tables, lists and `time`**: numbers, flags and text.
- **Any element**: text, flags, enumerated keywords and scroll positions.
- **ARIA states and texts**: strings for assistive technology. The properties that take
  elements (`ariaControlsElements`) are not on the list.

Left out:

- URL: `href`, `src`, `srcset`, `action`, `formAction`, `data`, `cite`, `background`,
  `longDesc`, `poster`, `ping`, `attributionSrc`, and the parts of a link's URL (`host`, `search`, ...).
- Code or markup: `srcdoc`, `innerHTML`, `outerHTML`, `text`, `textContent`, `innerText`,
  `outerText`, `content` and `httpEquiv` (a `meta` refresh).
- CSS text: `style`, `media`, `sizes`.
- Where or how a form or link goes: `target`, `formTarget`, `method`, `formMethod`, `enctype`,
  `formEnctype`, `acceptCharset`, `dirName`, `type`, `rel`, `download`.
- Security settings: `nonce`, `integrity`, `sandbox`, `allow`, `csp`, `crossOrigin`,
  `referrerPolicy`.
- Ids, names and classes: `id`, `htmlFor`, `headers`, `name`, `useMap`, `className`,
  `classList`, `part`, `slot`.
- In doubt: `pattern` (a slow regular expression can hang the page), `autocomplete` (can make
  the browser fill in personal data), `contentEditable`, `capture`, `webkitdirectory`,
  `isMap`, `length` of a `select`, `popoverTargetAction`, `command`, properties of a single
  browser (`switch`, `autoPictureInPicture`, `virtualKeyboardPolicy`, `elementTiming`), and obsolete layout attributes (`align`,
  `bgColor`).
- Of no use: `valueAsDate` (a signal is never a `Date`: it throws), read-only properties
  (assigning throws).

Before (compiles today) and after:

```rust
a data-bind:url__prop.href { "home" }                  // error
a "data-bind:url__prop.href" { "home" }                // unchecked, the way out
video data-bind:at__prop.current-time__event.timeupdate {}  // unchanged
```

```text
error: `__prop.href` would set the unchecked property `href` from a signal
       help: only properties that take any value safely are allowed: https://balduinlandolt.github.io/locksley/reference/datastar.html#properties-data-bind-may-set
       help: a signal you trust: quote the name, `"data-bind:url__prop.href"` (unchecked)
```

With a value (`data-bind__prop.href=$url`) the last help is
`"data-bind__prop.href"=(signal::name)`: a quoted name does not take `$name`, and
`signal::name` is what `$name` stands for. The list is too long for a help, so the help links
the book's table; `ModifierRole::PropertyName` holds the link. A tag close to an allowed one gets a first help
"did you mean `__prop.value-as-number`?" (`valueasnumber`).

With several tags (`__prop.href.value`) the existing error suggests the first one only when
it is allowed; otherwise the help links the list.

Upper case anywhere stays one error, on the name. When the property is not allowed, the helps
are "write the name in lower case, the key and the `__prop` name in kebab-case" and the quoted
name in kebab-case, so that `selectedDate` does not lead to `selecteddate`. An uppercase key
(`myUrl`) gets "quote the whole name" without a concrete one: `myurl` is another signal.

## Where the rule lives

The list, the criterion and the conversion only in `locksley_syntax::datastar`; the check
pass reads them through the table. ARCHITECTURE.md names the list next to
`ARIA_BOOLEAN_STATES` and says how to extend it.

## Tests

- `syntax/tests/datastar_check.rs`: each allowed property compiles, in kebab-case; the
  issue's properties are errors, with the exact help, keyed and with a value; close names
  suggest; no help suggests a name that is an error; quoted names pass; the uppercase help.
- `syntax/tests/datastar_table.rs`: `property_name` against the values above; every entry
  survives the round trip through kebab-case; the book's table equals the constant.
- trybuild `compile_fail_datastar/datastar-bind-prop.rs`: `href`, `inner-h-t-m-l`,
  `form-action`, the value form, a typo.
- `locksley/tests/js.rs`: the quoted name and an allowed property render unchanged.

## Docs

`book/src/reference/datastar.md` ("Names" and "Keys that set code or a URL"),
`book/src/reference/coming-from-maud.md` (a row), decision 0011, ARCHITECTURE.md.

## Commits

1. `docs(changes): plan for bind-prop-allowlist`
2. `feat(syntax)!: allow only harmless properties in data-bind __prop`, with a
   `BREAKING CHANGE:` footer. Rule, tests, and the book's reference. Done when
   `just check-all` passes and the issue's template is an error.
3. `docs: decisions and docs for bind-prop-allowlist`: decision 0011, ARCHITECTURE.md; deletes
   this plan.

## Risks

- A harmless property is missing: the error names the way out, and adding one is not
  breaking.
- A custom element can give any property its own meaning, also `value`. That is the app's
  code, and `bind` writes `value` there without `__prop` as well.

## Questions

- **Q1. The first list?** User's decision: every property where any value is harmless.
- **Q2. `textContent`?** Options: allow it, allow it except on `script` and `style`, leave
  it out. Call: leave it out. It runs code on an empty `script`, and the table's rules do
  not look at the element. `data-text` covers the common case.
- **Q3. Where does the list hang?** Call: on `ModifierRole::PropertyName`, so the generic
  checker needs no Datastar name.
- **Q4. A special help per property (`href`: render it on the server)?** Call: no, one help
  for all; the agreed way out is the quoted name.

- **Q5. A narrower way out?** User's decision (2026-12-28): candidate A of the next section, in
  this change.

## A narrower way out (candidate A is implemented)

A custom element's own property (`data-bind:tags__prop.selected-tags`) is what `__prop` is
for, and it always needs the way out. Quoting the whole name also turns off the checks of the
key (upper case), of `__event` and `__case`, and of the value (`$name` does not compile, any
string does).

### A: quote only the tag

```rust
tag-picker data-bind:tags__event.change__prop."selected-tags" {}
a data-bind__prop."href"=$url { "home" }
```

- **Today**: the parser ends the name before `."`, so `."selected-tags"` is a class after an
  attribute: two check errors without a value, a parse error with one.
- **Parser** (`html_name`): in a `data-` name, a `.` followed by a string literal continues the
  name, but only after a fragment that contains `__`. That needs a flag of its own, because
  the existing one is also set by a `:`; after a key (`data-on:click ."md:flex"`) it stays a
  class. A quoted class written after a modifier becomes a tag, as `.card` does today.
- **The quoted tag comes last.** Rust reads `"selected-tags"__event` as one literal with the
  suffix `__event`, and the parser drops suffixes today without an error. So `__event` and
  `__case` go before `__prop` (Datastar does not care about the order), and a suffix on the
  literal has to be an error with a help that says so. Splitting the suffix into a modifier
  would work too, but costs a new kind of token in the tree and in the printer.
- **Checker**: a quoted fragment is allowed exactly as the tag of a property-name modifier and
  skips the list there. Its form stays checked (`[a-z][a-z0-9-]*`: upper case would not
  survive the browser). Every other quoted part of a Datastar name stays an error. The places
  that take "has a quoted fragment" for "unchecked name" (`js_value` and others in `check.rs`,
  `value_helper` and `attr` in `generate.rs`) have to let this one form through as a checked
  name. Names outside Datastar must keep today's test: `aria-"labelledby"` is unchecked, and
  would become an error.
- **Printer and formatter**: they already write quoted fragments, glued. Round-trip and
  corpus cases are needed, no new rule.
- **Renderer**: nothing; a quoted fragment renders its text.
- **Still checked**: attribute, key, `__case`, `__event`, repeated modifiers, the value and
  its type. `$url` works. Unchecked: which property it is.
- **Reads**: quotes mean "unchecked" as in `."md:flex"` and `"data-theme"`, on exactly the part
  that is unchecked. The rule "fully quoted or not at all" gets one exception, and the order
  of modifiers one rule that Datastar does not have. The book's text on quoted names changes.

### B: a named marker

A string wrapper as `PreEscaped` has no place in a name, so the marker is a modifier of
Locksley's own:

```rust
tag-picker data-bind:tags__prop-unchecked.selected-tags__event.change {}
```

- **Today**: parses; the check reports an unknown modifier.
- **Parser, printer, formatter**: nothing.
- **Checker**: a second spelling of `prop` in the table, without the list, and the rule that
  the two exclude each other.
- **Renderer**: has to rewrite the name to `__prop.selected-tags`. It is the first name that
  does not render as written.
- **Still checked**: the same as with A.
- **Reads**: loud, and easy to search for. But it looks like Datastar syntax and is not (0006:
  names keep Datastar's spelling), it cannot be copied to or from Datastar's documentation, and
  a later Datastar modifier could collide with it.

### Recommendation

A. It renders as written, keeps every other check and uses a sign that already means
"unchecked". The cost is one flag and one new error in the parser, one check rule and one helper
for the "unchecked name" test. A search for `__prop."` finds its uses. The help of the new
error would then name only `__prop."href"`, for the key and the value form alike, and the
special case `=(signal::name)` goes away. The whole quoted name stays for names Locksley does
not know. With the test for other names unchanged, it breaks no template that compiles, except
one that has a literal with a suffix in a name, so it can come in this change or in a later one;
in this change the help text changes only once.

### As implemented

- The help of a refused property names only the quoted property: ``quote the property,
  `__prop."href"` (unchecked)``, with "at the end of the name" when another modifier follows.
  This replaces the quoted whole name in "Design" and in items 4 and 7 of the log.
- Only the first tag of a modifier can be quoted, directly after the name that holds the `__`.
  After another tag, `."md:flex"` stays a class: glued to an integer tag it would not lex.
- `"x"__event` is an error with and without the `datastar` feature; its help writes the name in
  the right order.
- `names::is_unchecked_attribute` is the test for an unchecked name; `quoted_tag` finds the tag.
  A quoted fragment after a `.` exists only in this form, so other names keep their behaviour.
- Helps write a quoted tag with its quotes.

Chromium 159 and Firefox 162 gave the same results for every row of the table above and for the
quoted property, also on a custom element with an accessor `selectedTags` and `__event`.

## Decision log

(T) marks what a template author sees.

Rule (commit 2):

1. (T) Q1 (vetoed, 2026-12-28): the first list held 19 common properties and left others for
   later. New: every property where any value is harmless, 135 of them, by group in "Design",
   which also names what is left out and why.
2. (T) Q2: `textContent`, `innerText` and `text` are errors: on a `script` they are code, and
   the table's rules do not look at the element.
3. (T) A custom element's own properties are errors unless they are on the list; they need the
   quoted name.
4. (T) Q4: one help for every property. It links the list in the book (since the list has 135
   names; before, the help held the list) and names the quoted form.
   With a value that form is `"data-bind__prop.href"=(signal::name)`, because `$name` does not
   compile after a quoted name.
5. (T) A property close to an allowed one gets a did-you-mean (`valueasnumber`), which Datastar
   would have ignored silently before.
6. (T) Several tags: the first is suggested only when it is allowed.
7. (T) Upper case with a refused property: the helps give the quoted name in kebab-case, lower
   case for an all-caps tag, and no concrete name for an uppercase key (`myurl` is another
   signal than `myUrl`). Confirmed in the browser.
8. The hint about a class written after a modifier is not on this error: it would follow every
   refusal, and is right only for a class after a bare `__prop`.
9. Q3: the list hangs on `ModifierRole::PropertyName`: one home, and the checker stays generic.
10. The book lists the properties too; a test keeps its table equal to the constant.

Accepted review findings:

11. `srcDoc` is offered as `src-doc`. In the browser that sets `srcDoc`, which means nothing,
    while the real property is `srcdoc`. The help is right for real camelCase names; the check
    does not know every DOM property.
12. A typo in the attribute name with a refused property (`data-bnd:url__prop.href`) gets no
    suggestion, as `data-atr:href` gets none.
13. A name with a second error (an unknown modifier, a second tag) is quoted as written.
14. `sizes` gets "did you mean `__prop.size`?", although it is a property of its own: the check
    does not know the refused ones by name.
15. A review of the final 135 entries for safety alone found none to remove. Closest call, kept:
    `spellcheck` and `writingSuggestions` can turn browser help back on in a field where the
    author turned it off, and some browsers send the text to a service for it. That is the
    browser's default for every field and a setting of the user.
