# Template syntax

The template syntax is [Maud 0.28's](https://maud.lambda.xyz/), with the differences
listed on this page and in [Classes, ids and id references](classes-and-ids.md) and
[Datastar attributes](datastar.md).

## Macros and runtime API

| Item | What it is |
|---|---|
| `html! { .. }` | a template, evaluated to `Html` (a `const` when it has no splices) |
| `html_lazy! { .. }` | a template rendered when it is spliced or written, as `HtmlLazy` |
| `Html` | rendered HTML: `into_string`, `from_already_escaped`, `from_already_escaped_const` |
| `Trusted`, `json` | code and data for [`script` and `style`](#script-and-style) |
| `ToHtml` | what a splice `(x)` renders through, before `Display`; implemented for strings, numbers, `Html`, ... |
| `Output`, `display`, `DOCTYPE` | Maud's names and meaning |
| `ids!`, `id!`, `Id`, `IdRef`, `IdRefList` | ids ([Classes, ids and id references](classes-and-ids.md)) |
| `js!`, `derive(Signals)`, `locksley::datastar`, `locksley::js` | feature `datastar` |

Moving from Maud is a path change (`maud::` to `locksley::`) plus the rules in
[Coming from Maud](coming-from-maud.md). The deprecated `Markup` alias is not there.

## Elements

```rust
# use locksley::html;
# mod id {
#     locksley::ids! { shelf, shelf-title }
# }
# mod class {
#     pub(crate) const PANEL: &str = "panel";
#     pub(crate) const WIDE: &str = "wide";
#     pub(crate) const FIELD: &str = "field";
# }
# let wide = true;
let markup = html! {
    section #shelf.panel.wide[wide] aria-labelledby=#shelf-title {
        h2 #shelf-title { "New books" }
        input.field type="search" name="q";
        br;
    }
};
# assert_eq!(
#     markup.into_string(),
#     concat!(
#         r#"<section class="panel wide" id="shelf" aria-labelledby="shelf-title">"#,
#         r#"<h2 id="shelf-title">New books</h2>"#,
#         r#"<input class="field" type="search" name="q"><br></section>"#,
#     ),
# );
```

The order is fixed: the tag, then the `#id` and `.class`es, then named attributes, then
a body `{ .. }` or `;` for a void element (`br;`, not `br /`). An `#id` or `.class`
after the first named attribute is an error that shows the reordered element (Maud
allows any order). The rendered order is the classes, the id, then the named
attributes. A nameless element (`.x { .. }`, `#y { .. }`) is a `div`.

An HTML parser drops a line break directly after `<textarea>`, `<pre>` and `<listing>`. When
the content of one starts with a line break, Locksley writes a newline in front of it, so the
page keeps the line break (a `textarea` in `svg` or `math` gets none: the parser drops nothing
there):

```rust
# use locksley::html;
let text = "\nDear reader"; // as submitted, with a blank first line
assert_eq!(
    html! { textarea { (text) } }.into_string(),
    "<textarea>\n\nDear reader</textarea>",
);
```

## Attributes

- `name="text"`, `name=(expr)` (escaped), `name=[option]` (omitted for `None`),
  `name` alone (an empty attribute), `name[cond]` (an empty attribute when `cond` holds).
- `.class[cond]` is a toggled class.
- Names may contain `-` and `:` (`aria-label`, `xml:lang`). A quoted name
  (`"data-theme"=(theme)`) is written as is and is not checked against Locksley's
  tables, but it must be a valid attribute name ([Attribute values](#attribute-values)).
- In a name that starts with a bare `data-`, once a `:` or a `__` has appeared, a `.`
  continues the name (`data-on:input__debounce.300ms`, `data-bind:form.title`). In other
  names a `.` ends the name: `xml:lang .x` is an attribute and a misplaced class.
- `id` and `class` take only `(expr)` or `[option]`; write `#x` and `.x.y` for
  literals ([Classes, ids and id references](classes-and-ids.md)). Attribute names
  compare ASCII-case-insensitively for these rules (`ID`, `Class`).

## Attribute values

An attribute value is text. Every splice in it (`name=(expr)`, `name=[option]`, a splice in
a block value `name={ "a" (b) }` or in control flow inside one, a class splice `.(expr)`,
an element id `#(expr)` or `#{ "row-" (n) }`) renders through `Display` and is escaped.
Strings, numbers, `bool`, `Id` and typed routes render as they do in text. Markup does not
compile: `Html`, `HtmlLazy` and an app type that implements only `ToHtml` have no
`Display`, and markup written into an attribute could end the value and add attributes of
its own.

With the feature `strict-values`, an element's `#(expr)` additionally takes only an `Id`
([Classes, ids and id references](classes-and-ids.md)).

```rust
# use locksley::html;
# let title = "Dune & \"Arrakis\"";
# let count = 3;
let markup = html! { p title=(title) tabindex=[Some(count)] aria-label={ "Books: " (count) } {} };
# assert_eq!(
#     markup.into_string(),
#     r#"<p title="Dune &amp; &quot;Arrakis&quot;" tabindex="3" aria-label="Books: 3"></p>"#,
# );
```

```rust,compile_fail
# use locksley::html;
let note = html! { b { "Note" } };
// error: attribute values are text: `Html` is markup or has no `Display`
let markup = html! { p title=(note) {} };
```

A type with both `ToHtml` and `Display` renders its `Display` text in an attribute and its
`ToHtml` markup in text. An app type that implements only `ToHtml` gets a `Display` impl to
be used as a value.

**Quoted names** (`"data-theme"=(theme)`) must be attribute names: not empty, and without
whitespace, control characters, `"`, `'`, `>`, `/` or `=` (`"x onclick"="y"` is an error).
A quoted name is otherwise unchecked, and it is the way past the rules below.

**Event handlers.** The attributes that the HTML Standard and related specifications list
as event handler content attributes (`onclick`, `onload`, `onpointerdown`, `ontouchstart`,
`onanimationend`, ..., and SVG's `onbegin`, `onend`, `onrepeat`;
compared ASCII-case-insensitively) take a string literal or nothing: `onclick="history.back()"`
is the author's own code and compiles, while `onclick=(x)`, `onclick=[x]` and
`onclick={ .. }` do not. Names that only start with `on` (`only`, `onboarding-step`) are
plain attributes. Write `data-on:click=js!{ .. }` instead; a handler built from text, which
you have reviewed, goes in a quoted name, `"onclick"=(x)`.

```rust,compile_fail
# use locksley::html;
# let handler = "go()";
// error: event handler attributes take only a literal
let markup = html! { button onclick=(handler) {} };
```

**URL attributes.** `href`, `src`, `action`, `formaction` and `xlink:href` (any case) take
a URL with the scheme `http`, `https`, `mailto` or `tel`, or a relative one (`/books`,
`x.css`, `?q=1`, `#top`, `//host/x`). A string literal, or a block of only literals, is
checked when the template compiles: `href="javascript:void(0)"` is an error. Every other
value (a string, a typed route, a block) compiles and is checked when it renders; a
rejected scheme renders as `about:invalid#locksley`, and the value is not echoed. Leading
whitespace, and whitespace or control characters in a scheme (before the first `:`, when
no `/`, `?` or `#` comes first), are rejected too, because browsers ignore them
(`java<tab>script:`); `my file.html` is a relative URL and passes. There is no URL type:
values stay text. A quoted name, `"href"=(x)`, is unchecked.

```rust
# use locksley::html;
let user_url = String::from("javascript:alert(1)");
let markup = html! { a href="/books" { "Books" } a href=(user_url) { "Link" } };
assert_eq!(
    markup.into_string(),
    r#"<a href="/books">Books</a><a href="about:invalid#locksley">Link</a>"#,
);
```

```rust,compile_fail
# use locksley::html;
// error: `href` takes a URL with the scheme `http`, `https`, `mailto` or `tel`
let markup = html! { a href="javascript:void(0)" { "Run" } };
```

The SVG elements `animate`, `animateTransform` and `set` write `values`, `to`, `from` or
`by` into the attribute that `attributeName` names. When that is a URL attribute (ASCII
whitespace around the name is ignored), or when `attributeName` is not a literal, the four
take only literals, which are not checked: `animate attributeName="opacity" values=(x)`
compiles. A value you trust goes in a quoted name, `"values"=(x)`. The keys
`data-attr:values`, `data-attr:to`, `data-attr:from` and `data-attr:by` are errors in the
same cases ([Datastar](datastar.md#keys-that-set-code-or-a-url)).

```rust,compile_fail
# use locksley::html;
# let url = "/books";
// error: `values=(..)` would animate `href` to an unchecked URL
let markup = html! { svg { a { animate attributeName="href" values=(url) {} } } };
```

With the feature `strict-values`, URL attributes take only literals and typed routes
([The `strict-values` feature](strict-values.md)).

**`srcdoc`** renders like an element body, then goes into the attribute escaped once more.
A string is text, so the frame shows it as text; `Html` is markup, so the frame renders
it; a literal is text, as in a body. A block mixes both.

```rust
# use locksley::html;
let name = "<Ada>";
let markup = html! {
    iframe srcdoc=(name) {}
    iframe srcdoc=(html! { p { "Hi" } }) {}
};
assert_eq!(
    markup.into_string(),
    r#"<iframe srcdoc="&amp;lt;Ada&amp;gt;"></iframe><iframe srcdoc="&lt;p&gt;Hi&lt;/p&gt;"></iframe>"#,
);
```

## Splices and text

Text is a string literal. A word directly after a string (`"a"b`) is an error, here and in
names and values: Rust reads both as one literal. `(expr)` splices any value with `ToHtml` or, without
that, `Display`, escaped; a spliced `Html` is not escaped again. With the feature `maud`, Maud's
`ToHtml` goes before `Display` ([The `maud` bridge](crates-and-features.md#the-maud-bridge)). `@let x = ..;` binds a value inside a block. In `script` and `style`
other rules hold.

## `script` and `style`

A browser takes the text in `script` and `style` as code and decodes no entities in it. So a
value directly inside them says what it is:

| Value | `script` | `style` | Written as |
|---|---|---|---|
| a number (`u32`, `f64`, ...), a `bool` | yes | yes | itself |
| `json(&value)`: data | yes | no | JSON (feature `json`; needs `serde::Serialize`) |
| `Trusted(text)`: code you vouch for | yes | yes | itself, end tags escaped |
| `Html`, `html!`, `html_lazy!`; `maud::Html` (feature `maud`) | yes | yes | its HTML |
| a string, any other type | no | no | |

```rust
# use locksley::html;
use locksley::{Trusted, json};

const THEME: &str = "nav > a { color: teal }"; // or include_str!("theme.css")
let (title, width) = ("Dune </script>", 120);
let markup = html! {
    style { (Trusted(THEME)) " .cover > img { width: " (width) "px }" }
    script type="application/json" { (json(&[title])) }
    script { "let title = " (json(title)) ";" }
    script type="text/template" { p { (title) } }
};
assert_eq!(
    markup.into_string(),
    concat!(
        "<style>nav > a { color: teal } .cover > img { width: 120px }</style>",
        r#"<script type="application/json">["Dune \u003c\/script\u003e"]</script>"#,
        r#"<script>let title = "Dune \u003c\/script\u003e";</script>"#,
        r#"<script type="text/template"><p>Dune &lt;/script&gt;</p></script>"#,
    ),
);
```

A string does not compile, because it would run as code:

```rust,compile_fail
# use locksley::html;
let name = "Ada";
// error: `str` cannot be spliced directly into `script` or `style`
let markup = html! { script { "greet(\"" (name) "\");" } };
```

- **`json`** brings the quotes of a string itself: write none around it. It panics if the
  value does not serialize (a map with struct keys, for example); to handle that, call
  `serde_json::to_value` first and pass its result. `<`, `>`, `&`, `'`, `/`, U+2028 and
  U+2029 are written as JSON escapes, so a value cannot end the element or a JavaScript
  comment.
- **`Trusted`** is for JavaScript, JSON and CSS from your code or your files, never for text
  from a user. A `</script`, `</style` or `</noscript` in it is written `<\/script` and so
  on, and in a `script`, `<script` is written `<\u0073cript`: the same text in a string. Only
  code that reads its own source (`String.raw`) sees the difference. `Trusted` compiles
  nowhere else; HTML you vouch for is `Html::from_already_escaped`.
- **A string in a stylesheet:** set a custom property on an element,
  `div style={ "--accent: " (color) } {}`, and use `var(--accent)` in the CSS. The value is
  still CSS: check it if it comes from a user.
- **Literals** are written as they are. One with an end tag, or in a `script` with `<!--` or
  `<script`, is an error that shows the escaped form.
- **Nested elements and templates** are HTML, with HTML's escaping, as in the
  `text/template` above.
- **`script;` and `style;`** do not compile, since they write no end tag: `script src="/app.js" {}`.
- In an `svg` or `math` of the same template the browser does decode entities, so literals
  and `Trusted` are escaped as HTML there (not in `foreignObject`, `desc` and `title`, whose
  content is HTML again). The accepted values are the same. Put no `script` or `style` in
  MathML: Locksley applies SVG's three exceptions there too (`math { desc { style { .. } } }`,
  `math { svg { title { style { .. } } } }`), while the browser reads tags in such code, and it
  escapes the code in `mtext` and the like, where the browser decodes nothing.

### What the compiler does not catch

These compile and are probably mistakes. The lint
[`script_style_splice`](lints.md#script_style_splice) reports most of them:

- **Quotes around `json`:** `"let x = \"" (json(name)) "\";"` ends the string at once, and
  the value runs as code. In a template literal (backticks) a `${..}` in the value runs.
  Write `"let x = " (json(name)) ";"`.
- **`json` in a regular expression literal:** a `[` in the value makes your closing `/` part
  of the expression. Write `"new RegExp(" (json(pattern)) ")"`, with a pattern that is yours.
- **`Trusted` around text that is not yours:** `Trusted(format!(..))`, `Trusted(&user.css)`.
- **`(html! { (name) })` as code:** the text runs as code, HTML-escaped or not. Use
  `json(name)`.
- **`Html::from_already_escaped` as code:** an end tag in it ends the element. Use `Trusted`.
- **`Trusted` in `script type="text/template"`:** its escapes are JavaScript's, not HTML's.
  Use a nested element or `html!`.
- **A `script` in a `script`, or a `style` in a `style`:** the inner end tag ends the outer
  element.
- **A tag split over two `Trusted` values or two literals** (`"</" "script>"`): each piece is
  checked alone.
- **A float in a `script`:** an infinite one is written `inf` or `-inf`, which is not a JavaScript
  number.
  `json` writes `null`.
- **A template with a `script` or `style`, spliced into an `svg` or `math` of another
  template:** the browser reads tags in its code there, such as the `<a` in `i<a`. Write
  the `svg` in the same template.

## Control flow

```rust
# use locksley::html;
# mod id {
#     locksley::ids! { books, book-(u32) }
# }
# mod class {
#     pub(crate) const SOLD_OUT: &str = "sold-out";
# }
# pub struct Book { pub id: u32, pub title: &'static str, pub sold_out: bool }
# pub enum Filter { All, InStock }
# let books = [Book { id: 7, title: "Dune", sold_out: true }];
# let filter = Filter::All;
let markup = html! {
    @if books.is_empty() {
        p { "No books." }
    } @else {
        ul #books {
            @for book in &books {
                li #book-(book.id).sold-out[book.sold_out] { (book.title) }
            }
        }
    }
    @match filter {
        Filter::All => a href="/books?filter=in-stock" { "In stock only" },
        Filter::InStock => a href="/books" { "All books" },
    }
};
# assert_eq!(
#     markup.into_string(),
#     concat!(
#         r#"<ul id="books"><li class="sold-out" id="book-7">Dune</li></ul>"#,
#         r#"<a href="/books?filter=in-stock">In stock only</a>"#,
#     ),
# );
```

Keywords take `@`: `@if`, `@else`, `@if let`, `@for`, `@while`, `@match`, `@let`.
`@let` lives inside a block.

## Other differences from Maud

- Toggled classes never produce a stray space: `p.a[on].x` renders `class="x a"` (Maud
  renders `class=" xa"`), and `p.a[off].b[on]` renders `class="b"`.
- After a syntax error the parser recovers and reports later errors too, and the macro
  still expands everything that parsed, so splices around a typo are still
  type-checked.
- Diagnostics are plain `compile_error!`s, the same on stable and nightly; help texts
  are extra `help: ...` lines in the message.
- A duplicate `#id` is reported but does not stop the expansion.
- A hard error skips the whole failed markup (an element, or a control flow construct up
  to its `;` or body). When the error sits in a splice or another non-brace group, the
  skip runs on to the next `;` or brace group and can take the following markup with
  it; skipped markup is neither type-checked nor checked for its own errors. A skipped
  `@let` can cause follow-up "cannot find value" errors, and variables whose only uses
  were skipped can cause unused-variable warnings.
- Not ported from Maud: the framework integrations other than axum (actix-web, rocket,
  warp, poem, salvo, submillisecond; see
  [Use routes from any router](../how-to/routes.md)), the `json` feature (Rust values
  reach JavaScript through `js!`, JSON-encoded) and the deprecated `Markup` alias.
