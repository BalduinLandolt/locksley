# Datastar attributes

With the feature `datastar`, `html!` knows [Datastar](https://data-star.dev/) 1.0.5
([attribute reference](https://data-star.dev/reference/attributes)):

```rust
# use locksley::{Signals, html, js};
# #[derive(Default, Signals)]
# pub(crate) struct PageSignals { pub pop: String, pub title: String }
# mod signal { pub(crate) use super::page_signals::*; }
# fn main() {
# let toggle = js! { $pop = $pop == "menu" ? "" : "menu" };
# let close = js! { $pop = "" };
# let theme = "dark";
let markup = html! {
    button data-on:click__debounce.500ms=(toggle) { "Menu" }
    div data-on:keydown__window=(close) {}
    input data-bind=$title;
    html "data-theme"=(theme) {}
};
# assert!(markup.into_string().ends_with(r#"<html data-theme="dark"></html>"#));
# }
```

The table follows Datastar 1.0.5, which `locksley::datastar::VERSION` holds as a string
([Datastar versions](#datastar-versions)).

## Names

- **Every `data-*` name is Datastar's.** A name that starts with `data-` (any case) is
  checked against the table: unknown names are errors with a did-you-mean
  (`data-txt` -> `data-text`, `data-on-click` -> `data-on:click`). A data attribute
  that is not Datastar's is written with a quoted name and is not checked:
  `"data-theme"="dark"`.
- **Names keep Datastar's spelling, unquoted.** Keys follow `:` (`data-on:click`,
  `data-style:--menu-x`); modifiers follow `__` and their tags `.`, without quotes:
  `data-on:input__debounce.300ms.leading`. Quoting a part (`data-on:"click"`) is an
  error. The macro checks required and forbidden keys (`data-on` needs one, `data-show`
  takes none), the modifiers of each attribute and their tags (a time such as `300ms`,
  `1s` or `500` first, then flags; `__threshold.25`; `__case.camel`; one name for
  `__prop.value`, one or more for `__event.change.input`), that no modifier repeats, and
  whether a value is needed (`data-show`), forbidden (`data-ignore`) or exclusive with a
  key (`data-bind:title` or `data-bind=(name)`).
- **Lowercase only.** Browsers lowercase attribute names, so `data-on:keyDown` would
  listen to `keydown` and `data-signals:myKey` define `mykey`. Upper case is an error,
  and the fix depends on how the attribute converts its key:
  - `data-bind`, `data-computed`, `data-indicator`, `data-ref` and `data-signals`
    convert the key to camelCase by default, so the kebab-case key is enough:
    `data-signals:my-key` defines `myKey` (`__case.pascal` for `MyKey`).
  - `data-on` leaves the key as is, and DOM event names are case-sensitive: write the
    lowercase event, `data-on:keydown`. Only a custom camelCase event needs
    `data-on:my-event__case.camel`.
  - `data-class` leaves the key as is: `data-class:is-open__case.camel` for the class
    `isOpen`.
  - `data-style` and `data-attr` use the key as written: CSS properties and attribute
    names are kebab-case (`data-style:background-color`, `data-attr:aria-label`). A
    case-sensitive attribute name (an SVG attribute `viewBox`) cannot be a key; use the
    object form, `data-attr=(expr)`. Custom properties are case-sensitive too, and
    Datastar 1.0.5 cannot set one with upper case in either form (the `data-style`
    object form lowercases its keys): name them in kebab-case (`--menu-x`).
  - `__prop` names are kebab-case too: Datastar converts `__prop.value-as-number` to
    `valueAsNumber`. Only some properties are allowed
    ([Properties `data-bind` may set](#properties-data-bind-may-set)).
- **A `.` after a modifier or a key continues a `data-` name.** In a name that starts
  with a bare `data-`, once a `:` or a `__` has appeared, a `.` continues the name:
  modifier tags (`__debounce.300ms.leading`) and signal paths in keys
  (`data-bind:form.title`, `data-signals:form.user.name=(e)`; Datastar keeps the dots
  and sets nested signals). Classes come before attributes, so write them first:
  `div.card data-ignore__self`. Written after, `.card` is part of the name, with or
  without the feature: with `datastar`, `div data-ignore__self .card` is an error
  ("`__self` takes no tags", with a help that states the rule), and so is a `.` in a
  key that is not a signal (`data-on:click .card`); without the feature nothing reports
  it and the attribute renders as `data-ignore__self.card`. On a signal key it is a
  valid path (`data-indicator:busy .card` is the signal `busy.card`), and after
  `__event`, which takes a list of event names, it is one more event. A float tag such
  as `__throttle.1.5s` is a syntax error (Rust lexes `1.5s` as one number); write
  `1500ms`.
- **Fully quoted or not at all.** Only a name that is one quoted literal
  (`"data-on:click"`) is unchecked; a partly quoted one (`"data"-on:click`,
  `"data-on":click`, `data-on:"click"`) is an error. The one exception is the property of
  `__prop` ([Properties `data-bind` may set](#properties-data-bind-may-set)).
- `data-on-interval`, `data-on-intersect` and `data-on-signal-patch` are plugins of their
  own: `data-on:interval` would listen to a DOM event named `interval`, which never
  fires, so it is an error, and so are the keys `intersect`, `signal-patch` and
  `signal-patch-filter`. For an event of your own with such a name, quote the
  attribute name (`"data-on:interval"`). Keys are not checked against anything else
  (event names, classes in `data-class:x`, signal names in `data-bind:x`).

## Values

A value is `js!{ .. }` (parsed by `html!` itself; see [js! reference](js.md)), a signal
`$name` (`data-bind`, `data-indicator`, `data-ref`), a splice `(expr)` or an option
`[option]` (rendered only for `Some`); string literals and blocks are errors. The value
goes through the trait of the attribute's kind, in `locksley::datastar`:

| Attribute | Value trait |
|---|---|
| `data-on:*`, `data-on-*`, `data-init`, `data-effect` | `StatementValue`: a `js!` value of any kind |
| `data-show`, `data-class:*` | `ConditionValue`: a `Bool` |
| `data-text`, `data-style:*` | `TextValue`: a `Str` or a `Num` |
| `data-attr:*`, `data-computed:*`, `data-signals:*` | `AttrValue`: any value kind; on a boolean ARIA state such as `data-attr:aria-expanded`, `AriaValue`, which renders a `Bool` as `String(..)` |
| `data-attr`, `data-class`, `data-style`, `data-computed` (the object forms without a key) | `Expression`: the app's own type (`js!` has no grammar for these objects) |
| `data-json-signals`, `data-on-signal-patch-filter` | `FilterValue`: a [filter](js.md#filters), `js!{ include = [$name] }` |
| `data-bind`, `data-indicator`, `data-ref` (without a key) | `SignalName`: `$name`, or a `js::Signal` |
| `data-signals` (without a key) | `Signals`: a struct with `derive(Signals)` |
| `data-nonce`, `data-preserve-attr` | any `Display` value, escaped (not `Html`) |

- The value traits other than `Expression`, `SignalName` and `Signals` take only `js!`
  values. They are sealed: an app cannot implement them.
- `Expression`, `SignalName` and `Signals` are markers with `Display` as supertrait,
  implemented by the app for its own types (`impl Expression for Expr {}`; references to
  them work too). Locksley renders the text escaped, so a value cannot break out of the
  attribute. Nothing is implemented for strings, so `data-show=("$open")` does not
  compile; the error points at the value.
- `data-signals` needs a value in both forms: without one, `data-signals:open` deletes
  the signal and `data-signals` does nothing.
- `data-nonce` does not take a string literal (a fixed nonce defeats the CSP);
  `data-preserve-attr` takes one (attribute names, no code). Both render the `Display`
  text escaped, never through `ToHtml`, so an `Html` value does not compile there.
  Datastar reads `data-nonce` only on `<html>`; on any other element it is an error.

```rust
use std::fmt;

use locksley::{datastar::Expression, html};

/// The classes of a row, as Datastar's object form.
struct RowClasses;

impl fmt::Display for RowClasses {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("{done: $done, late: $late}")
    }
}

impl Expression for RowClasses {}

# fn main() {
let markup = html! { li data-class=(RowClasses) { "Row" } };
assert_eq!(
    markup.into_string(),
    r#"<li data-class="{done: $done, late: $late}">Row</li>"#,
);
# }
```

Keep an `Expression`'s text fixed: Locksley escapes it for HTML only, so text built with
`format!` from user input is still script ([Datastar with Locksley](../explanation/datastar-with-locksley.md#security)).

## Keys that set code or a URL

`data-attr:<key>` sets an HTML attribute from a client-side expression. A key that is an
event handler attribute (`data-attr:onclick`, `data-attr:onpointerdown`) or `srcdoc` is an
error: use `data-on:click=js!{ .. }` for a handler and render `srcdoc` on the server. A
key that is a [URL attribute](syntax.md#attribute-values) (`data-attr:href`,
`data-attr:src`, `data-attr:action`, `data-attr:formaction`, `data-attr:xlink:href`) is an
error too, because nothing checks the scheme of a URL built in the browser: render the
plain attribute `href=(url)`, which is checked. For the same reason `data-attr:values`,
`data-attr:to`, `data-attr:from` and `data-attr:by` are errors on an SVG `animate`,
`animateTransform` or `set` whose `attributeName` is a URL attribute or not a literal
([Attribute values](syntax.md#attribute-values)); a `data-attr:attributename` key counts
as not a literal. A value you trust goes in a quoted name, `"data-attr:href"=(expr)`,
which is unchecked. The keyless object form `data-attr=(expr)` can set any attribute,
since the keys are in the expression, not in the name.

## Properties `data-bind` may set

`data-bind` with `__prop.<name>` assigns the signal to a DOM property of the element, and
nothing checks the value. Only properties where any value is harmless are allowed:

| Properties | Names after `__prop.` |
|---|---|
| Values and states of form controls | `value`, `value-as-number`, `default-value`, `checked`, `default-checked`, `indeterminate`, `selected`, `default-selected`, `selected-index`, `disabled`, `read-only`, `required` |
| Limits, hints and layout of form controls | `min`, `max`, `step`, `min-length`, `max-length`, `multiple`, `size`, `rows`, `cols`, `wrap`, `placeholder`, `label`, `accept`, `no-validate`, `form-no-validate`, `alpha`, `color-space` |
| Text selection | `selection-start`, `selection-end`, `selection-direction` |
| `progress` and `meter` | `low`, `high`, `optimum` |
| `details` and `dialog` | `open`, `return-value`, `closed-by` |
| Media and `track` | `current-time`, `volume`, `muted`, `default-muted`, `playback-rate`, `default-playback-rate`, `preserves-pitch`, `autoplay`, `controls`, `loop`, `plays-inline`, `preload`, `controls-list`, `disable-picture-in-picture`, `disable-remote-playback`, `kind`, `srclang`, `default` |
| Images, links and sizes | `alt`, `width`, `height`, `loading`, `decoding`, `fetch-priority`, `shape`, `coords`, `hreflang` |
| Tables, lists and `time` | `col-span`, `row-span`, `span`, `scope`, `abbr`, `start`, `reversed`, `date-time` |
| Any element | `title`, `lang`, `dir`, `translate`, `hidden`, `inert`, `popover`, `tab-index`, `access-key`, `autofocus`, `draggable`, `spellcheck`, `input-mode`, `enter-key-hint`, `autocapitalize`, `autocorrect`, `writing-suggestions`, `scroll-top`, `scroll-left`, `heading-offset`, `heading-reset` |
| ARIA states and texts | `role`, `aria-atomic`, `aria-auto-complete`, `aria-braille-label`, `aria-braille-role-description`, `aria-busy`, `aria-checked`, `aria-col-count`, `aria-col-index`, `aria-col-index-text`, `aria-col-span`, `aria-current`, `aria-description`, `aria-disabled`, `aria-expanded`, `aria-has-popup`, `aria-hidden`, `aria-invalid`, `aria-key-shortcuts`, `aria-label`, `aria-level`, `aria-live`, `aria-modal`, `aria-multi-line`, `aria-multi-selectable`, `aria-orientation`, `aria-placeholder`, `aria-pos-in-set`, `aria-pressed`, `aria-read-only`, `aria-relevant`, `aria-required`, `aria-role-description`, `aria-row-count`, `aria-row-index`, `aria-row-index-text`, `aria-row-span`, `aria-selected`, `aria-set-size`, `aria-sort`, `aria-value-max`, `aria-value-min`, `aria-value-now`, `aria-value-text` |

Any other property is an error. That covers properties that hold a URL (`href`, `src`,
`form-action`), markup (`inner-h-t-m-l`, `srcdoc`) or code (`text-content` on a `script`),
and also a custom element's own properties outside this list. For a signal you trust, quote
the property. Then nothing checks which property it is, and everything else in the attribute is
still checked:

```rust
# use locksley::{Signals, html};
# #[derive(Default, Signals)]
# pub(crate) struct PageSignals { pub tags: String }
# mod signal { pub(crate) use super::page_signals::*; }
# fn main() {
let markup = html! {
    tag-picker data-bind__event.change__prop."selected-tags"=$tags {}
};
assert_eq!(
    markup.into_string(),
    r#"<tag-picker data-bind__event.change__prop.selected-tags="tags"></tag-picker>"#,
);
# }
```

The quoted property ends the name, so other modifiers go before it: Rust reads
`"selected-tags"__event` as one string literal, and Locksley reports it. It is written in
kebab-case like the others (`selected-tags` for `selectedTags`). A quoted string after a bare
`__prop` is always its property, also across white space: in `data-bind:n__prop ."md:flex"` it
is not a class. Classes come before attributes.

ARIA names follow the property, not the attribute: `aria-value-now` for `ariaValueNow`.
The list is meant to be complete: if a harmless property is missing, open an issue.

## Text that reaches Datastar code

`js!` builds Datastar expressions from checked parts. Text reaches an expression only
through these reviewed escape hatches, and none of them checks what the text does:

- `Expression`, implemented by the app for a type rendered through `Display`: the keyless
  object forms (`data-attr`, `data-class`, `data-style`, `data-computed`).
- `SignalName`, implemented by `js::Signal` and by an app type.
- A quoted Datastar name (`"data-on:click"=(x)`), unchecked by design: Datastar Pro
  attributes, an app's own plugins and a newer Datastar than the table's.
- `Html::from_already_escaped` around a whole element.

Keep the text of these fixed, or build it from values the server controls.

## The feature is per build

A Cargo feature enabled by any crate in a build is on for every crate in that build, so
once one crate enables `locksley/datastar`, every `html!` in the build checks `data-*`
names. That is the intended model (one app, one Datastar version); a crate that must
stay unchecked writes quoted names. The table lives in `locksley_syntax::datastar`;
tools turn the rules on with `CheckOptions { datastar: true }`.

## Datastar versions

Each Locksley release checks against exactly one Datastar version,
`locksley::datastar::VERSION`. It does not support several versions at once.

An app vendors the bundle of exactly that version and compares the two in a test. The
bundle's first line names its version (`// Datastar v1.0.5`):

```rust,no_run
// In a `#[test]` function of the app; the path is relative to its Cargo.toml.
let bundle = std::fs::read_to_string("static/js/datastar.js").unwrap();
let expected = format!("// Datastar v{}", locksley::datastar::VERSION);
assert_eq!(bundle.lines().next(), Some(expected.as_str()));
```

The attribute table decides what kind of release a Datastar bump is:

- **The table changes** (a name, key, value or modifier that compiled is rejected, or
  the reverse): a breaking release, marked so in the changelog; from 0.1.0 until 1.0 that is
  a minor version (`0.1.x` to `0.2.0`).
- **The table stays the same**: a patch release. From 0.1.0 on `cargo update` can pick it
  up. The test above then fails, which is its purpose: vendor the new bundle.

While Locksley is at 0.0.x, every release may break: only the last number changes, and
Cargo treats each release as incompatible with the one before.
