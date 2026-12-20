# Value checks: checked attribute values

Status: implementing

Issues: value checks part a (text values, name rules) and part b (URL attributes,
`srcdoc`); links added when the issues exist.

Decisions this plan builds on: [0002](../decisions/0002-strictness-rule.md) (strict
about names, permissive about values), [0006](../decisions/0006-datastar-in-the-macro.md)
(Datastar), [0007](../decisions/0007-js-scope.md) (`js!`),
[0009](../decisions/0009-id-families.md) (id families, `strict-values`). Approved
2026-12-20 with the decisions in section 8, which revised the first draft. Not
implemented yet.

Locksley is **strict about syntax and names it can check, permissive about values
adopters need**; projects opt into more strictness through lint levels
([cli-check.md](cli-check.md): `locksley check`, `-D warnings` or `locksley.toml`; lint
names are snake_case) or the `strict-values` feature.

## Summary

The first draft said: `href`, `src`, `action`, `formaction` require a URL type; inline
event handler attributes do not compile; `style` is restricted; `<script>` gets the CSP
nonce. As decided:

- **Attribute values are text** (part a). Every splice in an attribute value renders
  through `Display`; markup (`Html`, `HtmlLazy`, an app type with only `ToHtml`) in an
  attribute value does not compile. Today it is written unescaped and can end the
  attribute: the one way a template can let an attacker add an attribute, and an added
  `data-on:*` attribute runs whatever the CSP allows.
- **Names** (part a). A quoted name must be a valid attribute name (`"x onclick"` is an
  error). Event handler attributes are WHATWG's list of handler names: a literal value
  compiles (lint `inline_handler`), a spliced value does not; the quoted name is the
  escape hatch. `data-attr:` keys that are handler names or `srcdoc` do not compile.
- **URLs** (part b). `href`, `src`, `action`, `formaction`, `xlink:href`: a literal is
  scheme-checked at compile time (http, https, mailto, tel or relative); every other
  value (strings, typed routes, blocks) compiles and is checked when rendered, a bad
  scheme rendering as `about:invalid#locksley` (Go `html/template` style). No new URL
  type. Lint `url_from_string`. The quoted name is the unchecked escape hatch. With
  `strict-values`, URL attributes take only literals and typed routes.
- **`srcdoc`** (part b) behaves like an element body: a `String` is text (escaped twice,
  so the frame shows it as text), `Html` goes in as markup.
- **Not rules:** `style` (any text, escaped as usual); quoted Datastar names (stay the
  escape hatch, lint `quoted_datastar_name`); the CSP nonce (dropped); splices inside
  `script` and `style` (a lint, and context escaping as a separate later item).

An existing app compiles unchanged unless it splices markup into an attribute value,
and renders byte-identical unless it renders a URL with a rejected scheme.

## 1. Risks in a server-rendered Datastar app, and what covers them

The middle column assumes a strict CSP of the kind a Datastar app typically runs:
`default-src 'self'; script-src 'self' 'unsafe-eval' <import map hash>; style-src
'self'; style-src-attr 'unsafe-inline'; form-action 'self'; base-uri 'none';
object-src 'none'` (Datastar compiles expressions with `Function`, hence
`'unsafe-eval'`). A library cannot assume a CSP, so the table also says what matters for
an adopter without one.

| Sink | Classic risk | Strict CSP | This plan |
|---|---|---|---|
| `href`, `xlink:href` with `javascript:` | script on click | blocked: `script-src` has no `'unsafe-inline'` | literal checked at compile time, others at render time |
| `action`, `formaction` with `javascript:` | script on submit | blocked (same, and `form-action 'self'`) | same |
| `src` (iframe) with `javascript:` | script in the frame | blocked (`script-src`) | same |
| `src` to another origin | exfiltration, tracking | blocked: `default-src 'self'` | nothing (not a scheme question) |
| `<base href>`, `object data`, `embed src` | hijacked URLs, plugins | blocked: `base-uri 'none'`, `object-src 'none'` | nothing |
| `on*=` handlers | script | blocked: no `'unsafe-inline'` | spliced values do not compile; literals are the author's |
| `srcdoc` with text | markup in a same-origin frame, which inherits the CSP but may load `'self'` scripts (the app's JS, Datastar) and run injected `data-*` expressions | **not covered** | text stays text (body semantics) |
| `style` with user text | UI redress, not script; `url(..)` exfiltration blocked by `default-src` | `style-src-attr 'unsafe-inline'` allows it | no rule (decided) |
| Datastar `data-*` values | expressions run as code | **not covered**: `'unsafe-eval'` | `js!` for unquoted names; quoted names stay the escape hatch, lint |
| An added attribute (attribute injection) | any of the above, and an injected `data-on:*` | **not covered** for `data-*` | markup in values and invalid quoted names do not compile |

**Escaping today.** Text and attribute values go through the same escape (`&`, `<`, `>`,
`"`; `locksley/src/escape.rs`, `macros/src/escape.rs`). Codegen always writes attribute
values in double quotes, so `'` needs no escape and an escaped value cannot leave its
attribute. Unquoted attribute names are limited by the grammar. Two gaps, both closed in
part a:

1. **Splices in attribute values render through `ToHtml`** (`render_to!` in
   `generate.rs::splice`), so `Html`, `HtmlLazy`, `maud::Html` and any app `ToHtml` that
   writes markup are pushed unescaped into the value. `title=(some_html)` whose markup
   has a `"` ends the attribute; what follows becomes attribute names, including
   anything a user typed into a text field of that markup (escaped for `&<>"`, but
   spaces and `=` are not escaped). The Datastar text values already render through
   `Display` for this reason (`tests/datastar.rs`,
   `nonce_and_preserve_attr_values_are_escaped_not_to_html`).
2. **Quoted attribute names are escaped but not validated** (`generate.rs::name`). A
   literal `"x onclick"="y"` renders `x onclick="y"`. Only an author can write it, but
   it defeats every name rule.

**Raw text elements.** Text inside `<script>` and `<style>` is escaped like any text:
safe (no `</script>` break-out) but wrong for content with `&`, `<`, `>` or `"`
(entities are not decoded there), which also breaks JSON in
`script type="application/json"`. Apps work around it today with
`Html::from_already_escaped` (an import map) or strings that avoid those characters (an
`@font-face` block). Decided: a lint for splices there now, and context escaping (escape
`</` instead of HTML-escaping) as a separate item after this plan (Q12).

## 2. Adopters

What an existing app sees, from a survey of a real Datastar application (a few hundred
templates):

- URL attributes hold typed routes, strings built from routes, hashed asset paths and an
  occasional external `https` link: all relative or `http(s)`, so the render-time check
  passes them and the output does not change.
- `style` values are literals such as `"display:none"` or helpers; quoted names are
  non-Datastar data attributes such as `"data-theme"`; `data-attr:` keys are ARIA states,
  `disabled` and data attributes. None hits a new rule.
- Block attribute values such as `aria-label={ "Move " (book.title) }` are text and keep
  compiling.
- Markup in an attribute value is not expected; compiling the app after part a confirms
  it.
- Inline `script` and `style` bodies (an import map, an `@font-face` block) are the
  lint's and context escaping's concern, not this plan's.

## 3. Part a: attribute values are text, and name rules

No new syntax.

### 3.1 Attribute values render through `Display`

Every splice inside a named attribute's value renders through `Display` instead of
`ToHtml`: the value `(expr)`, the option `[expr]`, a class splice `.(expr)`, and every
splice nested in a block value or control flow inside a value
(`aria-label={ "Move " (title) }`; `title={ @if c { (x) } }`). Codegen carries an
"inside an attribute value" flag through `markup`, `block` and `control_flow`, so no
path inside a value reaches `render_to!`. Exception: `srcdoc` (4.4).

```rust
#[diagnostic::on_unimplemented(
    message = "attribute values are text: `{Self}` is markup or has no `Display`",
    label = "not text",
    note = "an attribute value is escaped text; splice a `String`, a number or an `Id`, \
            or implement `Display` for the type. Markup (`Html`) cannot go into an \
            attribute value (except `srcdoc`)"
)]
pub trait AttributeValue {}
impl<T: Display + ?Sized> AttributeValue for T {}
```

Risk: with one blanket impl over `Display`, rustc may report the inner bound
("`Html` doesn't implement `std::fmt::Display`") instead of the trait's message. The
first task of part a is a trybuild case that shows which message appears; if it is
rustc's, the trait is dropped and the bound is `Display` directly (the message still
names the type at the value's span), or the impls are written out per type as for the
Datastar value traits.

Every `Display` type renders as today: `str`, `String`, `Cow`, integers (itoa and
`Display` give the same digits), `f32`/`f64` and `char` (already `Display` in
`ToHtml`), `bool`, `Id`, `Js`, `Signal`, typed routes. `Html`, `HtmlLazy` and
`maud::Html` have no `Display`, so they are rejected; an app type with only `ToHtml` is
rejected and gets `Display`. A type with both, whose two renderings differ, changes its
output. In Locksley, `prefer_render_over_display` splices into text only, but
`tests/datastar.rs::nonce_and_preserve_attr_values_are_escaped_not_to_html` pins
`p title=(Raw)` rendering `<p title="<b>"x"</b>">` (raw, through `ToHtml`): after part
a it renders `<p title="&lt;b&gt;&quot;x&quot;&lt;/b&gt;">`, and that test becomes the
regression test for this rule.

Not affected: element ids `#(expr)` (an `Id` under `strict-values`, 0009), id-reference
attributes (already `IdRef`), Datastar attributes (already their value traits), text
splices (markup stays markup there).

### 3.2 Quoted names must be attribute names

A quoted name that is empty or contains whitespace, a control character, `"`, `'`, `>`,
`/` or `=` (the characters the HTML tokenizer ends or rejects a name on) is an error,
with or without `datastar`. Closes `"x onclick"="y"` and `"data-x data-on:click"`.

### 3.3 Event handler attributes

An unquoted name that, ASCII-lowercased, is in WHATWG's list of event handler content
attributes (`onclick`, `onload`, `onpointerdown`, ...: the GlobalEventHandlers,
WindowEventHandlers and DocumentAndElementEventHandlers names, plus SVG's animation
handlers `onbegin`, `onend`, `onrepeat`) is an event handler attribute. Other names
that start with `on` are plain attributes: a custom element's `only` or
`onboarding-step` compiles.

- A single string literal value compiles (`onclick="history.back()"`): it is the
  author's code; lint `inline_handler` (warn) points to `data-on:*`.
- No value and a toggle (`onclick[cond]`) compile like any empty attribute.
- A splice, an option or a block value does not compile:

```
error: event handler attributes take only a literal: `onclick=(..)` would run text as script
  = help: write `data-on:click=js!{ .. }`; code that does not fit `js!` goes in a JS action file
  = help: a value you trust: quote the name, `"onclick"=(..)` (unchecked)
```

- The quoted name (`"onclick"=(x)`) is the unchecked escape hatch.

The table lives in `locksley_syntax::names` (one place), with the spec's date in a
comment and a test that it is sorted and lowercase. It is updated by hand when the spec
adds a handler; a missing new name only means that attribute is unchecked.

### 3.4 `data-attr` keys that set code (feature `datastar`)

`data-attr:<key>` whose key is an event handler name (3.3's table) or `srcdoc` does not
compile: Datastar would set it from a client-side expression. Help: `data-on:<event>`
for a handler; render `srcdoc` on the server. The quoted name stays the escape hatch.
URL keys (`data-attr:href`) compile; a lint (`datastar_url_attr`, working name) points
out the client-computed URL.

### 3.5 What stays a text channel into Datastar code

After `js!` and part a, text reaches a Datastar expression only through reviewed escape
hatches, documented as such in the book (reference "Datastar attributes", security
section):

- `locksley::datastar::Expression` (implemented by the app, rendered through `Display`;
  the keyless object forms `data-attr=`, `data-class=`, `data-style=`, `data-computed=`,
  plus `data-json-signals` and `data-on-signal-patch-filter`). A keyless `data-attr=`
  object can set any attribute, `href` and `onclick` included; 3.4 sees only keys in the
  name.
- `SignalName` (implemented by `Signal<K>`; an app may implement it).
- A quoted Datastar name (`"data-on:click"=(x)`): unchecked on purpose (Datastar Pro
  attributes, an app's own plugins, a newer Datastar than Locksley's table). Lint
  `quoted_datastar_name` (warn) fires on exact names Locksley knows.
- `Html::from_already_escaped` around a whole element.

### 3.6 Where the rules live

- `locksley_syntax::names`: the event handler table, the URL attribute table (part b)
  and one function `names::value_rule(&str) -> ValueRule` (`Plain`, `IdRef`, `IdList`,
  `Url`, `Srcdoc`, `EventHandler`) that `check` and `generate.rs::attr` both call,
  replacing the `is_id_ref_attribute` / `is_id_list_attribute` calls in `attr`; the
  quoted-name validity check.
- `locksley_syntax::check`: the checks (so `locksley check` reports them too); the
  `data-attr` key check with `CheckOptions::datastar`.
- Codegen: every splice inside an attribute value calls
  `::locksley::macro_private::attr_text(&mut output, &(expr))` (bound
  `AttributeValue`), spanned at the expression like the Datastar helpers, so the rustc
  error points at the value.

## 4. Part b: URL attributes and `srcdoc`

### 4.1 Which attributes

`href`, `src`, `action`, `formaction` and `xlink:href` (SVG links), in any ASCII case,
unquoted. Not included: `poster`, `cite`, `ping`, `srcset`, `background`, `data` (no
script from these; `object` is rare and covered by `object-src` where a CSP exists).
Also left out: `meta http-equiv="refresh" content="0;url=.."` and SVG `animate`
`values`/`to`, which can carry a URL but are written by authors only.

### 4.2 Values

| Form | Compiles | Rendering |
|---|---|---|
| a string literal: `"/books"`, `"app.css"`, `"https://example.org"`, `"#top"`, `"?sort=title"`, `"mailto:shop@example.org"`, `"tel:+1.."` | yes, scheme checked at compile time (4.3) | as today |
| a literal with a rejected scheme: `"javascript:void(0)"`, `"data:.."`, `" javascript:x"` | no (4.3) | |
| a splice or option of any `Display` type: `(route)`, `(string)`, `(format!(..))`, `[maybe_url]` | yes (with `strict-values`: routes only) | escaped as today; a rejected scheme renders `about:invalid#locksley` |
| a block: `{ "/books/" (id) }`, `{ (base) "/x" }` | yes (not with `strict-values`) | the whole rendered value is checked like a splice |
| `Html` or other markup | no (part a) | |
| `#name` | no, as today (an id reference on another attribute) | |
| quoted name: `"href"=(anything)` | yes | unchecked, as today |

No new type and no new trait: values stay `Display` (part a). Lint `url_from_string`
(warn) points out URL attributes fed from strings, for projects that want routes only.

### 4.3 The scheme rule

One rule, two copies: the macro checks literals at compile time, the runtime checks
everything else when rendering.

- Reject leading whitespace, and any ASCII control character or whitespace before the
  first `:`, `/`, `?` or `#` (browsers strip tabs and newlines inside a scheme:
  `java\tscript:`).
- If the text then starts with a scheme (`[A-Za-z][A-Za-z0-9+.-]*:`), its lowercase form
  must be `http`, `https`, `mailto` or `tel`.
- Without a scheme it is a relative reference and accepted: `/x`, `x.css`, `./x`, `?q`,
  `#f`, and also `//host` (`https:` to another host: an open redirect at worst, not
  script; `/\host` reads as `//host` in browsers, and a `TypedPath` capture does not
  percent-encode `\`: same verdict).
- `about:blank` is rejected; it joins the allowlist only if an adopter needs it (a
  literal can use the quoted name meanwhile).

Compile-time error for a literal:

```
error: `href` takes a URL with the scheme `http`, `https`, `mailto` or `tel`, or a relative URL: `javascript:` runs script
  = help: for an action write `data-on:click=js!{ .. }` on a `button`; for a page, link to its route: `href=(BookPage { id })`
  = help: a `data:` or other URL you trust: quote the name, `"href"="data:..."` (unchecked)
```

**Render time.** `::locksley::macro_private::url_value(&mut output, &(expr))` (and the
same around a block value) remembers the output length, writes the value escaped,
checks the bytes written, and on a rejected scheme truncates to the remembered length
and writes `about:invalid#locksley`. No allocation, a scan of the first few bytes.
Checking the escaped text gives the same verdict as the raw text: escaping changes only
`&<>"`, none of which is a scheme character or one of the delimiters `:/?#`, and a
browser decodes the entities before parsing the URL (so `javascript&colon;` is never
a scheme: `&` is escaped, in literals too). A render test pins this equivalence on the
shared case table.

The replacement is silent, as in Go's `html/template` (`#ZgotmplZ`): Locksley has no
logger, and the visible `about:invalid#locksley` in the page is the signal. The value is
not echoed anywhere.

The macro-side copy lives in `locksley_syntax` (a `url` module), the runtime copy in
`locksley` (the runtime never depends on `locksley-syntax`), kept in sync like the two
escape functions: same code, one shared case table, a `KEEP IN SYNC` comment, an
ARCHITECTURE.md invariant. The replacement text `about:invalid#locksley` is a constant
in the runtime only.

### 4.4 `srcdoc`

`srcdoc` (unquoted, any case) behaves like an element body: its value is rendered as a
body would be, then escaped once more for the attribute.

- A `String`, `&str` or other `Display` splice is text: escaped as text, then for the
  attribute, so `srcdoc=(user)` with `<b>` gives `srcdoc="&amp;lt;b&amp;gt;"` and the
  frame shows `<b>` as text.
- `Html` (and anything `ToHtml`) goes in as markup: escaped once for the attribute, so
  `srcdoc=(html! { p { "hi" } })` gives `srcdoc="&lt;p&gt;hi&lt;/p&gt;"` and the frame
  renders the paragraph.
- A string literal is text, as in a body (`srcdoc="<p>"` shows `<p>`); markup is
  written with `html!`.
- A block mixes them as a body does: `srcdoc={ "Hello " (name) (signature_html) }`.

This is the one attribute exempt from part a's text rule (3.1). Codegen renders the
value into a temporary buffer with the body's code path (`render_to!`) and appends that
buffer escaped. Maud renders a `srcdoc` literal or `String` as markup; this is a
deliberate difference, listed in the book's "Coming from Maud".

### 4.5 Id families and this plan

- **Fragment links.** `href=#name` stays an error. With families an adopter could want
  `href=#row-link-(id)`; allowing an id on URL attributes is decided when one asks.
- **`Id` stays `Display`.** Part a renders attribute splices through `Display`; `Id`
  must keep it.
- **`#(expr)`.** With `strict-values`, element id splices take an `Id`; part a's text
  rule covers the other splices (named attributes, classes, blocks).
- **Same code.** `names::value_rule` absorbs the id-reference lookups in `check.rs`'s
  attribute dispatch and `generate.rs::attr`.

## 5. Tests

trybuild, one file per rule, each with every form listed (`compile_fail/` without the
feature, `compile_fail_datastar/` with it, `compile_fail_strict/` with `strict-values`).

Part a, compile-fail:
- `attr-markup-value.rs`: `title=(html! {..})`, `title=(&html)`, `title=[Some(html)]`,
  `.(html)`, `title={ "a" (html) }`, `title={ @if c { (html) } }`, a `ToHtml`-only app
  type, `HtmlLazy`, `href=(html)`.
- `attr-name-quoted-invalid.rs`: `"x onclick"="y"`, `"a=b"`, `""`, `"a\"b"`, `"a'b"`,
  `"a/b"`, a tab and a newline in a name.
- `attr-event-handler-splice.rs`: `onclick=(s)`, `OnClick=(s)`, `onload=[Some(s)]`,
  `onclick={ "go(" (id) ")" }`, `onbegin=(s)` (SVG).
- `compile_fail_datastar/datastar-attr-key-unsafe.rs`: `data-attr:onclick`,
  `data-attr:onpointerdown`, `data-attr:srcdoc`.

Part a, pass and render (`tests/attributes.rs`, new):
- every `Display` type of 3.1 renders as before, in a splice, an option and a block;
- `onclick="history.back()"`, `onclick`, `onclick[c]`, `"onclick"=(s)`, `only=(x)`,
  `onboarding-step=(x)` compile and render as written;
- with `datastar`: `"data-on:click"=(x)` and `"data-theme"=(x)` compile and render as
  today; `data-attr:href=js!{ .. }` compiles.

Part b, compile-fail:
- `url-literal-scheme.rs`: `javascript:`, `JaVaScRiPt:`, `" javascript:"`,
  `"java\tscript:"`, `"java\nscript:"`, `"\u{1}javascript:"`, `vbscript:`, `data:`,
  `DATA:`, `about:blank`, and `javascript:` on `src`, `action`, `formaction` and
  `xlink:href`.
- `compile_fail_strict/url-string.rs`: a `String` and a block on each URL attribute.

Part b, pass and render:
- the shared scheme table (accepted and rejected texts) runs against both copies of the
  rule (syntax unit test, runtime unit test);
- render: each rejected text as a `String` splice, an option and a block
  (`{ "java" "script:x" }`, `{ (scheme) ":alert(1)" }`) renders
  `about:invalid#locksley`; accepted ones (relative, `#f`, `?q`, `//host`, https,
  mailto, tel, a `TypedPath` with an encoded capture) render as today; `[None]` omits;
  `"href"=(bad)` renders `bad` unchanged; a value with `&` and `"` checks the same as
  its raw text;
- `srcdoc`: a `String` twice escaped, `Html` once, a literal as text, a mixed block, an
  option.

The ported Maud tests need no edits for part b (their `href`/`src` literals pass 4.3);
for part a, any that splices markup into an attribute is listed in the decision log.

Existing tests and texts that change: the `Raw` assertion in `tests/datastar.rs` (3.1).
The `ToHtml` doctest in `locksley/src/lib.rs` (`href=(self.0)` with a `&'static str`)
keeps compiling. The quoted-Datastar-name helps in `syntax/src/check/table.rs` stay
(quoting stays the escape hatch).

## 6. Docs

Each part updates what it adds:

- Book, reference: a section "Attribute values" (text values, URL attributes and their
  render-time check, event handlers, `srcdoc`) in "Template syntax"; "Coming from
  Maud" gets rules for `title=(html)` (enforced), `onclick=(..)` (enforced),
  `onclick="..."` (lint `inline_handler`), `href=(user_string)` (render-time check, lint
  `url_from_string`), `href="javascript:.."` (enforced), quoted Datastar names (lint
  `quoted_datastar_name`), `srcdoc` as a body, validated quoted names; "Datastar
  attributes" lists the escape hatches of 3.5; "The `strict-values` feature" gets the
  URL attributes.
- ARCHITECTURE.md: the event handler and URL tables and `value_rule` live only in
  `names`; the scheme rule's two copies are kept in sync.
- `docs/decisions/`: a record for the value checks (the decisions of section 8).

## 7. Sub-steps and commits

### a: text values and name rules

Scope: 3.1 to 3.6 and their docs. Done when: the part a compile-fail cases pass, render
tests pin that every `Display` type renders as before, the book's examples compile,
`just check-all` passes.

Commit: `feat(locksley): attribute values are text, checked attribute names`.

### b: URL attributes and `srcdoc`

Commit: `feat(locksley): checked URL attributes and srcdoc as a body` (both copies of
the scheme rule, compile-time literal check, render-time check, the `strict-values`
bound, `srcdoc` codegen, tests, book, ARCHITECTURE.md).

Done when: every part b case passes; `just check-all` passes; the docs of section 6 are
updated.

Size: part a small to medium (one trait, a codegen flag, three checks, one table); part
b small (the scheme rule twice, one render helper, `srcdoc` codegen).

## 8. Decisions (user, 2026-12-20)

The first draft's questions and the answers. Where the answer differs from the draft's
recommendation, the reason is the library principle above.

- **Q1. Attribute values are text:** yes. Values render through `Display`; `Html` in an
  attribute value does not compile (3.1).
- **Q2. URL attributes:** `href`, `src`, `action`, `formaction`, `xlink:href` (4.1).
- **Q3. URL values (revised):** literals are scheme-checked at compile time (http,
  https, mailto, tel, relative). Strings, typed routes and blocks all compile;
  non-literal values are checked at render time and a bad scheme renders as
  `about:invalid#locksley`. Lint `url_from_string` (warn) (4.2, 4.3).
- **Q4. Name of a URL type:** moot, there is no new type.
- **Q5. Escape hatch for URLs:** only the quoted name `"href"=(x)`, unchecked.
- **Q6. Block values on URL attributes (revised):** they compile and are checked at
  render time like splices.
- **Q7. Event handlers (revised):** WHATWG's list of handler names (a table), not every
  `on*`, so a custom element's `only` or `onboarding-step` compiles. A literal value is
  allowed (lint `inline_handler`, warn); a spliced value does not compile; the quoted
  name `"onclick"=(x)` stays the escape hatch. Quoted names must be valid attribute
  names (`"x onclick"` is an error) (3.2, 3.3).
- **Q8. `style` (revised):** no rule; any text, escaped as usual.
- **Q9. `srcdoc` (revised):** behaves like an element body: a `String` is escaped as
  text (twice, so the frame shows it as text), `Html` goes in as markup (4.4).
- **Q10. Quoted Datastar names (revised):** not compile errors; they stay the escape
  hatch (Datastar Pro attributes, own plugins, newer Datastar). Lint
  `quoted_datastar_name` (warn, exact known names).
- **Q11. `data-attr` keys:** keys that are event handler names or `srcdoc` do not
  compile (the quoted form remains the escape hatch); URL keys compile, with a lint
  (3.4).
- **Q12. Nonce and raw text:** the nonce is dropped. Splices inside `script` and
  `style`: a lint now; context escaping there (escape `</` instead of HTML-escaping,
  which also fixes JSON in `script type="application/json"`) is a separate later item,
  not part of this plan.
- **Q13. `Expression` and `SignalName`:** kept, documented as reviewed escape hatches
  (3.5).
- **Q14. Split and order:** part a, then part b (section 7). Part b is small: a
  render-time URL check and `srcdoc`, no URL type.
- **Q15. `strict-values` covers URL attributes** (decided after the revision,
  2026-12-20): with the feature, `href`, `src`, `action`, `formaction` and `xlink:href`
  accept only literals (scheme-checked) and typed routes, so a `String` or block value
  does not compile. Without it, values are checked at render time and the lint
  `url_from_string` approximates from syntax. Only an application enables it (0002).

## Decision log

Decisions made during implementation, one line each with the reason.

- Process: the part a implementer ran as a background subagent, not in the foreground as
  implement.md says; the orchestrator did not touch the tree until it reported.
- 3.1 risk note: rustc prints the `AttributeValue` message (the `Display` bound shows
  only as a help line), so the trait is kept.
- `AttributeValue: Display` is a supertrait: `attr_text` needs `Display` from the bound.
- `ValueRule` has no `Url` or `Srcdoc` variants yet: they come with part b.
- `value_rule` takes the unquoted name; quoted names skip it. `is_id_ref_attribute` and
  `is_id_list_attribute` stay for the help paths in `check.rs`.
- An invalid quoted name is reported once and ends checking of that attribute: later
  diagnostics on a malformed name add noise.
- Class splices `.(expr)` are attribute text; `#(expr)` and id-reference values keep
  their own traits (3.1 "Not affected").
- Event handlers accept only a bare string literal; `onclick={ "a" }` is an error: a
  block is a value form the plan rejects.
- A type with both `ToHtml` and `Display` renders through `Display` in attributes
  (`attr_text` bypasses autoref specialization); pinned in `tests/attributes.rs`.
- The option form `[x]` on plain attributes takes its span from the condition, as the
  id-reference path does.
- `data-attr:` key helpers live in `syntax/src/datastar.rs`: the checker must hold no
  Datastar names (`the_checker_holds_no_datastar_names`).
- No ported Maud test splices markup into an attribute; none changed.
- Review round 1, fixed: the block id `#{ .. }` rendered splices through `ToHtml`
  (`p #{ (raw) }` could add an attribute); it is attribute text now. `#(expr)` stays as
  section 3.1 decided (to raise at the decisions stop).
- Review round 1, fixed: the handler table also covers CSS Animations and Transitions,
  Selection API and Touch Events handlers (`onanimationend=(s)` compiled and runs as
  script); the Pointer Events names stay for the same reason.
- Review round 1, fixed nits: `Js` and `Signal` render tests (under `datastar`, where
  they exist); quoted-name whitespace is ASCII only, as in the tokenizer; the handler
  help writes `"onclick"=(..)` as in 3.3.
- Block-id compile-fail cases live in `compile_fail_permissive/attr-markup-block-id.rs`:
  under `strict-values` `id_block` adds its own error and the shared `.stderr` differs.
- Accepted nit: Datastar helps keep the existing `"name"=..` spelling (house style in
  every Datastar help); only the new handler help follows 3.3's `=(..)`.
- Review round 2 (no criticals), fixed: the handler table adds CSS Scroll Snap
  (`onscrollsnapchange`, `onscrollsnapchanging`), Fullscreen (`onfullscreenchange`,
  `onfullscreenerror`), WebXR (`onbeforexrselect`) and the unspecified `onmousewheel` and
  `onsearch`, which browsers still run; interest invokers wait until they ship.
- Review round 2, fixed nits: the quoted-name help text comes from
  `names::ATTRIBUTE_NAME_RULE` next to the predicate (one place); the doc comment is
  wrapped; the `compile_fail_permissive/` comment names its second use.
- Part b, `strict-values` "typed route": the bound is `js::Route` (every `TypedPath` is
  one under `typed-routing`, which implies `datastar`); without `datastar` URL attributes
  take literals only. `&route` is not accepted (a `&T` impl overlaps the blanket impl).
- Part b, block URL values: checked as a whole (mark, `attr_text` splices, `url_end`);
  under `strict-values` the `url_block(())` bound rejects them, as `id_block` does.
- Part b, `srcdoc`: the body renders into the output and `srcdoc_end` re-escapes the
  tail (same bytes as a temporary buffer); a literal is escaped twice at compile time so
  a literal-only template stays `const`.
- Part b, `href=(html)` moved to `compile_fail_permissive/attr-markup-url.rs`: under
  `strict-values` the `UrlValue` message appears instead.
- Part b, the `ToHtml` doctest in `locksley/src/lib.rs` writes `"href"=(self.0)`: a
  `&'static str` on `href` does not compile under `strict-values` (`--all-features`).
- Part b, the compile-time scheme error quotes the literal with `{:?}` so control
  characters are visible.
- Part b, scheme table: `1a:x` and `a_b:x` are not schemes, so relative; `/\host` is
  accepted (4.3).
- Part b review round 1 (no criticals), fixed: inner whitespace or control characters
  are rejected only when the first of `:/?#` is `:` (only then can a browser see a
  scheme); `href="my file.html"` is relative. Narrower than 4.3's wording, same verdict
  on every scheme. Leading whitespace stays rejected.
- Part b review round 1, fixed: a URL block of only literals is checked at compile time
  (`url::literal_text`, the single-literal error at the attribute span) and stays
  `const`; it also compiles under `strict-values`, being static text like a literal.
- Part b review round 1, fixed: the `strict-values` chapter's claims, the
  without-`datastar` case (literals only) in the book and the `UrlValue` note, a
  backwards comment on entity decoding, block cases on every URL attribute under
  `strict-values`.
- Part b review round 2 (no criticals, no warnings), fixed nits: a `strict-values` test
  pins that a block of literals compiles and stays const; the entity-decoding comment
  says the check reads escaped text and the browser the raw text; long doc lines wrapped.
- Accepted nit: under `strict-values`, `href=@if ..` reports the block error at the
  macro call site, as `element_id` does for the same case.
- For the decisions stop: 4.1 leaves out SVG `animate` `values`/`to`/`from` as "written
  by authors only", but a splice can feed them (`animate attributeName="href"
  values=(url)`).
