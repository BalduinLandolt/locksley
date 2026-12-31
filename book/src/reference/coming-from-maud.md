# Coming from Maud

Locksley's template syntax is Maud 0.28's, and the runtime keeps Maud's names (`html!`,
`Html`, `ToHtml`). Moving from Maud is a path change (`maud::` to `locksley::`) plus the
rules on this page. [Move an app from Maud](../how-to/move-from-maud.md) has the steps, and
`locksley migrate` does most of them. In short:

- Literal classes and ids are checked constants: `.book-list` is `class::BOOK_LIST`,
  `#page-title` is `id::PAGE_TITLE`, from the `class` and `id` modules in scope. The app
  generates `class` (for example in `build.rs` from its CSS); ids are declared with
  `locksley::ids! { page-title, .. }` in a module named `id`.
- Ids can be families with typed holes (`ids! { book-(i64) }`), written `#book-(id)` in
  templates and `id!{book-(id)}` in Rust code (braces: rustfmt rewrites `id!(..)`).
- Names follow `[a-z][a-z0-9_-]*`; anything else is quoted and unchecked (`."md:flex"`,
  `# "X"`; Rust 2024 needs the space after `#`).
- An element's `#id` and `.class`es come before its named attributes (Maud allows any
  order). `id` and `class` attributes take no string literals. Splices of constants
  (`.(class::X)`) compile; `locksley check` reports them.
- Id-reference attributes (`for`, `aria-labelledby`, ...) take ids, never strings: `#x`
  for one, `(#a #b)` for a list.
- Attribute values are text: a splice in a value renders through `Display`, so `Html` (and
  a type with only `ToHtml`) does not compile there. A quoted name must be a valid
  attribute name. Event handler attributes (`onclick`, ...) take a literal, never a
  splice. URL attributes (`href`, `src`, `action`, `formaction`, `xlink:href`) are
  scheme-checked: literals when compiling, other values when rendering. On SVG `animate`,
  `animateTransform` and `set`, the attributes `values`, `to`, `from` and `by` take only
  literals when `attributeName` is a URL attribute or not a literal. `srcdoc` renders like
  an element body (Maud writes its string as markup).
- Directly in `script` and `style`, a value is a number, a `bool`, `json(&value)` (`script`
  only), `Trusted(code)` or HTML, never a string, and literals are not escaped ([`script` and
  `style`](syntax.md#script-and-style)).
- A line break at the start of `textarea`, `pre` and `listing` is kept: Locksley writes one more
  newline, since the browser drops the first ([Elements](syntax.md#elements)). In Maud it is
  lost, so remove a `"\n"` that a template writes first to make up for it.
- With the feature `datastar`, every `data-*` name is checked against Datastar 1.0.5
  (unquoted, lowercase, Datastar's spelling), and values are typed `js!{ .. }`
  expressions, never strings. A `data-attr:` key cannot be an event handler, `srcdoc` or a
  URL attribute, nor set the values of an SVG animation that may change a URL.
  Non-Datastar data attributes are quoted: `"data-theme"="dark"`.
- The feature `strict-values` (applications only) makes `#(expr)`, `#{ .. }` and `js!`'s
  `#(expr)` take an `Id` only, and URL attributes take only literals and typed routes.
  Without it they accept strings, as Maud does.

## Same code, other HTML

These templates render differently in Locksley, without an error (the last one after its conversion). `locksley migrate` reports
each one in what it converts, since only then is it known that the template was Maud's.

| Template | Maud | Locksley | Repair |
|---|---|---|---|
| `div data-indicator:busy .card {}` | the class `card` | the attribute `data-indicator:busy.card` | write the class first: `div.card data-indicator:busy` (`migrate` does it) |
| `script { "a < b" }`, also in `style` | `a &lt; b`, which is no longer the code | `a < b` | check that the code is what you want |
| `textarea { "\nx" }`, also `pre` and `listing` | the browser drops the line break | it is kept | remove a line break that made up for the lost one |
| `iframe srcdoc="<p>Hi</p>" {}`, also a computed string | a paragraph | the text `<p>Hi</p>` | `srcdoc=(html! { p { "Hi" } })`, or `srcdoc=(Html::from_already_escaped(string))` for a `String` that you vouch for |
| `iframe srcdoc=(html! { .. }) {}` with `<` or `&` in its text | the browser reads that text as HTML | text | none needed |
| `li.active[on].item {}`: the first class has a condition and a later one has none | `class=" itemactive"` | `class="item active"` | none needed; check the style |
| `a href=(url) {}`, also `src`, `action`, `formaction`, `xlink:href` | any URL | `about:invalid#locksley` for a scheme outside the [rule](syntax.md#attribute-values) or whitespace at the start | trim the value; for another scheme see the rule |
| `p title=(x) {}`, `p.(x) {}`, `p #(x) {}`, where `x` has Maud's `ToHtml` and `Display` | the text of `ToHtml` | the text of `Display` | splice the text that you want |
| `p title=(next()) class={ "a-" (next()) } {}`, converted to `p.{ "a-" (next()) } title=(next()) {}` | runs `title` first | runs `class` first | only if both use the same changing state, such as a counter: compute the values with `@let` before the element |

`class` and `id` also come before the other attributes. A browser sees no difference, but a test
that compares strings can fail.

Without the feature `maud`, a value in an element body that has Maud's `ToHtml` and `Display`
renders its `Display` text as well ([The `maud` bridge](crates-and-features.md#the-maud-bridge)).

## The rules

Each row below has one of three marks. The Datastar rows assume the feature `datastar`.

- **enforced**: the macro or rustc rejects the wrong form. The row quotes the start of the
  error and names the trybuild case under `locksley/tests/` that pins it.
- **lint**: the wrong form compiles, and [`locksley check`](checking.md) reports it. The row
  links the lint and names its default level (`allow` reports only when a project turns it on).
- **convention**: nothing checks it.

## Maud and HTML habits

| Wrong | Right | Check |
|---|---|---|
| `div.(class::BOOK_LIST)` | `div.book-list` | **lint** [`constant_splice`](lints.md#constant_splice), `deny` by default: renders the same |
| `input #(id::NEW_TITLE);` | `input #new-title;` | **lint** [`constant_splice`](lints.md#constant_splice), `deny` by default: renders the same |
| `label for=(id::NEW_TITLE)` | `label for=#new-title` | **lint** [`constant_splice`](lints.md#constant_splice), `deny` by default: renders the same |
| `p id="legacy"`, `p class="panel lead"` | `p #legacy`, `p.panel.lead` | **enforced**: "write ids with `#name`", "write classes with `.name`" (`compile_fail/id-attribute-literal.rs`) |
| `p title="Note" .lead` | `p.lead title="Note"` | **enforced**: "`.lead` comes after the attribute `title`" (`compile_fail/order-class-after-attribute.rs`) |
| `br /` | `br;` | **enforced**: "void elements must use `;`, not `/`" (`compile_fail/void-element-slash.rs`) |
| `if late { .. }` | `@if late { p { "Delayed" } }` | **enforced**: "found keyword `if`" (`compile_fail/keyword-without-at.rs`) |
| `div.(if open { class::OPEN } else { class::CLOSED })` | `div.open[open].closed[!open]` | **lint** [`constant_in_class_splice`](lints.md#constant_in_class_splice), `warn` by default |
| `p #(Id::new("legacy"))` | `p #legacy` | **lint** [`constant_id_new`](lints.md#constant_id_new), `warn` by default: a constant id belongs in `ids!` |
| `p #(format!("book-{id}"))` | `p #book-(id)` | **lint** [`id_from_string`](lints.md#id_from_string), `warn` by default, where the syntax shows a string; an error under `strict-values` |
| `p #(id::book__(id))` | `p #book-(id)` | **lint** [`family_splice`](lints.md#family_splice), `deny` by default: renders the same |

## Attribute values

| Wrong | Right | Check |
|---|---|---|
| `p title=(markup)` with an `Html` or another markup value | `p title=(text)` | **enforced**: "attribute values are text" (`compile_fail/attr-markup-value.rs`) |
| `p #(markup)` with an `Html` or another markup value | `p #(row_id)` | **enforced**: "attribute values are text" (`compile_fail_permissive/attr-markup-element-id.rs`) |
| `button onclick=(handler)` | `button data-on:click=(save)` | **enforced**: "event handler attributes take only a literal" (`compile_fail/attr-event-handler-splice.rs`) |
| `button onclick="history.back()"` | `button data-on:click=(save)` | **lint** [`inline_handler`](lints.md#inline_handler), `warn` by default |
| `a href="javascript:void(0)"` | `a href="/books"` | **enforced**: "takes a URL with the scheme" (`compile_fail/url-literal-scheme.rs`) |
| `a href=(user_string)` | `a href=(page)` with a typed route | **lint** [`url_from_string`](lints.md#url_from_string), `warn` by default, where the syntax shows a string (a `&str` parameter, `format!`): checked when rendered (a rejected scheme renders `about:invalid#locksley`); an error under `strict-values` |
| `animate attributeName="href" values=(url)` | `animate attributeName="href" values="/a;/b"` | **enforced**: "would animate `href` to an unchecked URL" (`compile_fail/attr-animated-url-splice.rs`) |
| `iframe srcdoc="<p>Hi</p>"` | `iframe srcdoc=(html! { p { "Hi" } })` | convention (compiles; unlike Maud, `srcdoc` renders like an element body, so a string or literal is text and the frame shows `<p>Hi</p>`) |
| `p "x onclick"="y"` | `p "data-theme"=(theme)` | **enforced**: "is not an attribute name" (`compile_fail/attr-name-quoted-invalid.rs`) |
| `input value="x"required;` | `input value="x" required;` | **enforced**: "a string literal takes no suffix" (`compile_fail/string-suffix.rs`); Maud drops `required` |

## `script` and `style`

| Wrong | Right | Check |
|---|---|---|
| `script { "let x = \"" (name) "\";" }` | `script { "let x = " (json(name)) ";" }` | **enforced**: "cannot be spliced directly into `script` or `style`" (`compile_fail/raw-text-values.rs`) |
| `style { (css_string) }` | `style { (Trusted(CSS)) }` | **enforced**: "JavaScript or CSS you vouch for" (`compile_fail/raw-text-values.rs`) |
| `script { "let x = '</script>';" }` | `script { r"let x = '<\/script>';" }` | **enforced**: "`</script` can end the element" (`compile_fail/raw-text-literals.rs`) |
| `script src="/app.js";` | `script src="/app.js" {}` | **enforced**: "has no end tag" (`compile_fail/raw-text-unclosed.rs`) |
| `script { "let x = \"" (json(name)) "\";" }` | `script { "let x = " (json(name)) ";" }` | **lint** [`script_style_splice`](lints.md#script_style_splice), `warn` by default: the value runs as code, since `json` brings its own quotes |

## Id references

| Wrong | Right | Check |
|---|---|---|
| `label for="new-title"` | `label for=#new-title` | **enforced**: "`for` takes an id, not a string" (`compile_fail/id-ref-string-literal.rs`) |
| `section aria-labelledby=#books-title #books-hint` | `section aria-labelledby=(#books-title #books-hint)` | **enforced**: "comes after the attribute `aria-labelledby`", "a list of ids is written in parentheses" (`compile_fail/order-id-after-attribute.rs`) |
| `p aria-describedby=(#title-hint)` | `p aria-describedby=#title-hint` | **lint** [`id_list_of_one`](lints.md#id_list_of_one), `deny` by default: renders the same |
| `label for=#(row_id)` | `label for=(row_id)` | **lint** [`spliced_id_reference`](lints.md#spliced_id_reference), `deny` by default: renders the same |
| `label for=(#new-title #title-hint)` | `label for=#new-title` | **enforced**: "`for` takes one id, not a list" (`compile_fail/id-list-on-single-id-attribute.rs`) |
| `p title=#title-hint` | `p title=(hint)` | **enforced**: "are only for id-reference attributes" (`compile_fail/id-ref-wrong-attribute.rs`) |
| `label for=(row.as_str())` | `label for=(Id::new(&row))` | **enforced**: "id-reference attributes take an `Id`, not `&str`" (`compile_fail/id-ref-not-id.rs`) |

## Quoted escape hatches only when needed

A quoted name is unchecked. Use it only for a name the naming rule cannot express (a
utility class with `:`, an id from elsewhere with upper case) or for a data attribute
that is not Datastar's.

| Wrong | Right | Check |
|---|---|---|
| `div."panel"`, `p # "books"` | `div.panel`, `p #books` | **lint** [`quoted_checkable_name`](lints.md#quoted_checkable_name), `warn` by default: the quotes skip the check |
| `div.md:flex` | `div."md:flex"` | **enforced**: "mixes bare and quoted parts or contains `:`" (`compile_fail/class-name-unchecked.rs`) |
| `p #"Legacy-Note"` | `p # "Legacy-Note"` | **enforced** by rustc: "invalid string literal" (Rust 2024 reserves `#"`) (`compile_fail/id-quoted-without-space.rs`) |
| `html data-theme=(theme)` | `html "data-theme"=(theme)` | **enforced**: "unknown Datastar attribute `data-theme`" (`compile_fail_datastar/datastar-unknown-name.rs`) |
| `button "data-on:click"=(save)` | `button data-on:click=(save)` | **lint** [`quoted_datastar_name`](lints.md#quoted_datastar_name), `warn` by default: the quotes skip the name and type checks; with a string (`="save()"`) no lint reports it |

## Datastar names and values

| Wrong | Right | Check |
|---|---|---|
| `p data-show="$open"` | `p style="display: none" data-show=js!{ $open }` | **enforced**: "Datastar values are typed: `data-show` takes `js!{ .. }`, not a string literal" (`compile_fail_datastar/datastar-string-literal.rs`) |
| `p data-show=("$open")`, `p data-text=(format!(..))` | `p data-text=js!{ $title }` | **enforced**: "`data-show` and `data-class:*` take a condition", "`data-text` and `data-style:*` take text or a number" (`compile_fail_datastar/datastar-value-type.rs`) |
| `html data-nonce="abc"` | `html data-nonce=(nonce)` | **enforced**: "`data-nonce` takes the request's nonce, not a string literal" (`compile_fail_datastar/datastar-string-literal.rs`) |
| `body data-nonce=(nonce)` | `html data-nonce=(nonce)` | **enforced**: "Datastar reads `data-nonce` only from `<html>`" (`compile_fail_datastar/datastar-nonce-element.rs`) |
| `button data-on-click=(save)` | `button data-on:click=(save)` | **enforced**: "unknown Datastar attribute `data-on-click`", "did you mean `data-on:click`?" (`compile_fail_datastar/datastar-unknown-name.rs`) |
| `div data-on:keyDown=(close)` | `div data-on:keydown=(close)` | **enforced**: "attribute names are lowercase in the browser (`data-on:keyDown` defines `data-on:keydown`)" (`compile_fail_datastar/datastar-uppercase.rs`) |
| `div data-on:myEvent=(picked)` | `div data-on:my-event__case.camel=(picked)` | **enforced**: "(`data-on:myEvent` defines `data-on:myevent`)", "`data-on:my-event__case.camel`" (`compile_fail_datastar/datastar-uppercase.rs`) |
| `input data-bind:newTitle` | `input data-bind:new-title` | **enforced**: "(`data-bind:newTitle` defines `data-bind:newtitle`)", "write the key in kebab-case: `data-bind:new-title`"; a kebab-case key defines `newTitle` (`compile_fail_datastar/datastar-uppercase.rs`) |
| `input data-bind:title=$title` | `input data-bind=$title` | **enforced**: "`data-bind` takes a key or a value, not both" (`compile_fail_datastar/datastar-value-presence.rs`) |
| `p data-show {}` | `p style="display: none" data-show=js!{ $open }` | **enforced**: "`data-show` needs a value" (`compile_fail_datastar/datastar-value-presence.rs`) |
| `div data-ignore=(x)` | `div data-ignore` | **enforced**: "`data-ignore` takes no value" (`compile_fail_datastar/datastar-value-presence.rs`) |
| `div data-ignore__self .card` | `div.card data-ignore__self` | **enforced**: "`__self` takes no tags" (`compile_fail_datastar/datastar-order.rs`) |
| `button data-on:click__throttle.1.5s=(save)` | `button data-on:click__throttle.1500ms=(save)` | **enforced**: "`1.5s` cannot be a modifier tag" (`compile_fail_datastar/datastar-float-tag.rs`) |
| `input data-on:input__debounse.300ms=(search)` | `input data-on:input__debounce.300ms=(search)` | **enforced**: "`__debounse` is not a modifier of `data-on`" (`compile_fail_datastar/datastar-modifiers.rs`) |
| `button data-attr:onclick=js!{ $handler }` | `button data-on:click=(save)` | **enforced**: "would set code from a client-side expression" (`compile_fail_datastar/datastar-attr-key-unsafe.rs`) |
| `a data-attr:href=js!{ $url }` | `a href=(page)` | **enforced**: "would set an unchecked URL from a client-side expression" (`compile_fail_datastar/datastar-attr-key-unsafe.rs`) |
| `a data-bind:url__prop.href` | `a href=(page)` | **enforced**: "would set the unchecked property `href` from a signal" (`compile_fail_datastar/datastar-bind-prop.rs`) |
| `animate attributeName="href" data-attr:values=js!{ $urls }` | `animate attributeName="href" values="/a;/b"` | **enforced**: "`data-attr:values` would animate `href` to an unchecked URL" (`compile_fail_datastar/datastar-attr-key-animated-url.rs`) |
| `button data-on:"click"=(save)` | `button data-on:click=(save)` | **enforced**: "write Datastar names unquoted" (`compile_fail_datastar/datastar-quoted-fragment.rs`) |
| `div data-on:interval=(keep_alive)` | `div data-on-interval__duration.60s=(keep_alive)` | **enforced**: "listens to a DOM event named `interval`, which never fires" (`compile_fail_datastar/datastar-dash-plugin.rs`) |
| `div data-on:intersect=(load_more)` | `div data-on-intersect__once=(load_more)` | **enforced**: "Datastar's `intersect` is the attribute `data-on-intersect`" (`compile_fail_datastar/datastar-dash-plugin.rs`) |
| `p data-show=js!{ $open }` alone | `p style="display: none" data-show=js!{ $open }` | **lint** [`data_show_without_hidden`](lints.md#data_show_without_hidden), `allow` by default: avoids a flash before Datastar runs ([attributes](https://data-star.dev/reference/attributes#data-show)) |

`data-on-interval`, `data-on-intersect` and `data-on-signal-patch` are plugins of their
own in 1.0.5. The bundle splits a name at the first `__`, then at the first `:`, so
`data-on:interval` is the plugin `on` with the event `interval`, and `data-on-interval`
is the plugin `on-interval`. Locksley does not check `data-on` keys against event names,
except the names of the `data-on-*` attributes (`interval`, `intersect`, `signal-patch`,
`signal-patch-filter`).

## `js!` values and signals

| Wrong | Right | Check |
|---|---|---|
| `p data-show=js!{ $pop === "x" }` | `p data-show=js!{ $pop == "x" }` | **enforced**: "write `==`: `js!` always renders `===`" (`compile_fail_datastar/js-triple-equals.rs`) |
| `p data-show=js!{ $count == "3" }` | `p data-show=js!{ $count == 3 }` | **enforced**: "js!: cannot compare `Num` with" (`compile_fail_datastar/js-kinds.rs`) |
| `button data-on:click=js!{ if $pop { $pop = "" } }` | `button data-on:click=js!{ if $pop != "" { $pop = "" } }` | **enforced**: "js!: a condition is a `Bool`" (`compile_fail_datastar/js-kinds.rs`) |
| `p data-show=js!{ $pop }` | `p data-show=js!{ $pop != "" }` | **enforced**: "`data-show` and `data-class:*` take a condition" (`compile_fail_datastar/js-attribute-kinds.rs`) |
| `p data-show=js!{ if $open { $pop = "" } }` | `p data-show=js!{ $open }` | **enforced**: "takes one value, not statements" (`compile_fail_datastar/js-block-in-value.rs`) |
| `div data-style:left=js!{ $menu_x + 8 }` | `data-style:left=js!{ @menuLeft($menu_x) }` | **enforced**: "`+` is not part of `js!`" (`compile_fail_datastar/js-operators.rs`) |
| `button data-on:click=js!{ document.getElementById(trigger).focus() }` | `button data-on:click=js!{ @focusId(trigger) }` | **enforced**: "is JavaScript's global, not available in `js!`" (`compile_fail_datastar/js-global.rs`) |
| `input data-on:keydown=js!{ evt.target.blur() }` | `input data-on:keydown=js!{ if evt.key == "Enter" { el.blur() } }` | **enforced**: "is not in `js!`'s table for evt" (`compile_fail_datastar/js-members.rs`) |
| `button data-on:click=js!{ (format!("$title = '{name}'")) }` | `button data-on:click=js!{ $title = name }` | **enforced**: "is a value, not a statement" (`compile_fail_datastar/js-value-as-statement.rs`) |
| `div data-on-intersect=js!{ @get(Route::Search) }` | `div data-on-intersect=js!{ @get(Route::Search, signals = none) }` | **enforced**: "`@get` states which signals it sends" (`compile_fail_datastar/js-actions.rs`) |
| `button data-on:click=js!{ @post(Route::Save, form = "#edit") }` | `button data-on:click=js!{ @post(Route::Save, form = #edit) }` | **enforced**: "`@post` takes `form` or `form = #id`" (`compile_fail_datastar/js-action-options.rs`) |
| `button data-on:click=js!{ @post(Route::Save, contentType = "form") }` | `button data-on:click=js!{ @post(Route::Save, form) }` | **enforced**: "`@post` has no option `contentType`" (`compile_fail_datastar/js-action-options.rs`) |
| `button data-on:click=js!{ @post(Route::Save, headers = { Cookie: "a=1" }) }` | `button data-on:click=js!{ @post(Route::Save, headers = { "X-CSRF-Token": token }) }` | **enforced**: "a page cannot set the header `Cookie`" (`compile_fail_datastar/js-action-objects.rs`) |
| `input data-bind=$titel` | `input data-bind=$title` | **enforced** by rustc: "cannot find value `titel` in module `signal`" (`compile_fail_datastar/js-data-bind.rs`) |
| `#[serde(rename_all = "camelCase")]` on a signals struct | `#[derive(Default, Signals)]` with the field names as signal names | **enforced**: "would make the signal name differ from the field name" (`compile_fail_datastar/signals-serde-rename.rs`) |
| an `Option<String>` signal field | a String field, empty for none | **enforced**: "`derive(Signals)` does not support `Option<String>`" (`compile_fail_datastar/signals-unsupported-type.rs`) |
| a signal that no `js!` uses | `#[signals(server)]` on a field only the server reads | **enforced** under `-D warnings`: "is never used" (`compile_fail_datastar/signals-unused.rs`, `compile_fail_datastar/signals-unused-local.rs`) |
| `#[signals(server)]` on a local signal (a name starting with `_`) | `#[signals(server)]` on a field without the leading `_` | **enforced**: "Datastar never sends `_menu_x` to the server" (`compile_fail_datastar/signals-server-local.rs`) |
| a patch struct with a field no signal declares, or of another kind | `#[signals(patch)]` | **enforced**: "cannot find value `popp` in module `signal`", "this patch field is a" (`compile_fail_datastar/signals-patch.rs`) |

`$name` is `signal::name` and `#name` is `id::NAME`, resolved where the template is
written; an identifier starts a Rust value, never a JavaScript variable. The
[js! reference](js.md) has the whole grammar.

## User text in an expression

Never splice user text into an expression. Wrapped in an app `Expression` type (an
object form) it compiles, and it is still script injection:

```rust
# use std::fmt;
# use locksley::html;
# struct Classes(String);
# impl fmt::Display for Classes {
#     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
#         f.write_str(&self.0)
#     }
# }
# impl locksley::datastar::Expression for Classes {}
# let user_input = "x";
// wrong: compiles, and the user's text runs as JavaScript
let classes = Classes(format!("{{done: $query === '{}'}}", user_input));
let markup = html! { li data-class=(classes) {} };
```

Keep the expression's text fixed and carry the value in a signal, patched by the server
or bound with `data-bind`.
