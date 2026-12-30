# Classes, ids and id references

## Element ids and classes

- **Ids and classes come before named attributes.** `p #intro .lead title="x" {}`
  compiles; a `#` or `.` after the first named attribute does not. The error names the
  misplaced items and the attribute they follow, and its help shows the reordered
  element when that is a valid template (not on an element with two ids, where the
  duplicate id is reported too):

  ```text
  error: `.lead` comes after the attribute `title`: an element's `#id` and `.class`es
         come before its named attributes
         help: write `p .lead title="x" {}`
  ```

  This removes two ambiguities: a `.` after a modifier or a key of a `data-` name always
  belongs to that name (`data-on:click__debounce.500ms`, `data-bind:form.title` need no
  quotes), and a forgotten id-list bracket (`aria-labelledby=#a #b`) is an error whose
  help shows the list form, instead of silently making `#b` the element's id. `locksley fmt`
  does not reorder anything.
- **Literal classes and ids are checked.** `.book-list` refers to the constant
  `class::BOOK_LIST`, `#page-title` to `id::PAGE_TITLE`, resolved where the template is
  written (any `class` or `id` module in scope, also through `use`). A misspelling is
  rustc's "cannot find value" error at the name; a constant whose value is not the name
  is a compile error too; a constant no template uses gets the `dead_code` warning. The
  rendered text is the literal, so a template without splices is still a constant.
  rustc's "a constant with a similar name exists" help shows the constant's spelling
  (`.BOOK_LIST`); write the name as it is in the CSS (`.book-list`). Without a `class` or `id`
  module in scope the error is rustc's generic "use of unresolved module or unlinked
  crate `class`" (with a `cargo add` hint that does not apply).
- **The naming rule.** A checked name matches `[a-z][a-z0-9_-]*`. Its constant is the
  name in upper case with `-` replaced by `_` and `_` by a middle dot, U+00B7
  (`book-list` -> `BOOK_LIST`, `h2` -> `H2`, `card--active` -> `CARD__ACTIVE`,
  `card__title` -> `CARD··TITLE`, `#main_nav` -> `id::MAIN·NAV`), so two names never share
  a constant ([when to write one](../how-to/classes-from-css.md#name-a-class-in-rust-code)).
  Other names (upper case, `:`, a leading digit or `_`) are errors with help. The parts of
  an id family have no `_`.
- **Names that Rust does not lex.** In `.col-2__element` Rust reads `2__e` as the start of a
  number with an exponent: "expected at least one digit in exponent". The same holds for
  `.m-2e`. Write `.(class::COL_2··ELEMENT)`, which is checked, or `."col-2__element"`,
  which is not (after a name that ends in a digit with a space before the `.`). An id like that cannot be declared; write `# "col-2__element"`.
- **The `class` module is the app's.** Locksley reads no CSS. The contract: a module
  named `class` in scope with one `pub(crate) const NAME: &str = "name";` per class,
  named by the rule ([Generate the `class` module from CSS](../how-to/classes-from-css.md)).
- **`id` and `class` take only `(expr)` or `[option]`.** A string literal (`id="x"`,
  `class="x y"`), a block, `@if`/`@match` or no value would bypass the checks and is an
  error; write `#x` / `.x.y`. This also holds for `ID`, `Class` and so on.
- **Escape hatches are quoted.** `."md:flex"`, `# "x"` and `for=# "x"` are not checked,
  and neither is an attribute with a quoted name (`"id"="x"`, `"for"="x"`). In Rust 2024
  `#"x"` is a reserved token, so a quoted id keeps a space after `#` (`locksley fmt`
  prints it that way).
- **Literals over splices of constants.** `.(class::X)`, `#(id::X)`, `for=(id::X)` and
  `#(id::book__(x))` compile and render the same as `.x`, `#x`, `for=#x` and `#book-(x)`.
  [`locksley check`](checking.md) reports them (the lints
  [`constant_splice`](lints.md#constant_splice) and [`family_splice`](lints.md#family_splice));
  `locksley check --fix` writes the literal. A constant of another module (`admin::id::X`) has no literal form and is not reported.
- **`#(expr)`** on an element takes any `Display` value (rendered as escaped attribute
  text), and `#{ .. }` a block; markup does not compile. With the feature
  [`strict-values`](strict-values.md) `#(expr)` takes an `Id` only and `#{ .. }` does not
  compile.

## `ids!`

```rust
mod id {
    locksley::ids! {
        /// The page heading.
        page-title,
        new-title,
    }
}
# assert_eq!(id::NEW_TITLE.to_string(), "new-title");
```

gives `pub(crate) const PAGE_TITLE: Id<'static> = Id::new("page-title");` and so on.
Entries follow the naming rule and may carry doc comments; quoted names, duplicates and
other attributes are errors.

## Id families

Ids with typed holes, declared in the same `ids!`:

```rust
mod id {
    locksley::ids! {
        /// A book row, `book-7`.
        book-(i64),
        user-(i64)-access,
        row-(&'static str)-(i64),
    }
}
# let (book, user) = (7, 3);
# let markup = locksley::html! { li #book-(book) {} p #user-(user)-access {} p #row-("new")-(book) {} };
# assert_eq!(
#     markup.into_string(),
#     r#"<li id="book-7"></li><p id="user-3-access"></p><p id="row-new-7"></p>"#,
# );
```

- A template writes them as they render: `li #book-(book.id)`, `label for=#book-(book.id)`,
  an item of an id list, and in `js!` (`@focusId(#book-(book.id))`).
- The literal's shape must be declared, so a misspelling does not compile. A shape is
  literal parts and holes, starting with a literal part, joined by single `-`, with no
  two holes side by side.
- Up to four holes, each an integer of up to 64 bits (written in decimal) or a
  `&'static str` key (from the code, never from data; an empty key or one with
  whitespace panics). The hole types are sealed (`IdPart`); for anything else use
  `Id::new`.
- Two entries of the same shape are a duplicate. Families that can render the same id
  (`row-(&'static str)-(i64)` and `row-link-(i64)`) are allowed.
- In Rust code, `id!{book-(n)}` is the same `Id`. Write it with braces, because rustfmt
  rewrites `id!(..)` and `id![..]` (plain Rust code gets `id! {..}`, the same call, and
  the hole stays glued). `id!{page-title}` on a fixed id is an error: use the constant.

## `Id`

`Id` is `Copy`. `Id::new` (a `const fn`) rejects empty ids and ids with whitespace (in a
`const`, at compile time). `Id::new(&s)` makes an id from a computed string without
allocating. There is no `as_str`: a family member has no single string without
allocating, so use `Display`. `Display`, `Eq` and `Hash` go by the rendered text (a
family member equals the `Id::new` of the same text), so `Id` constants are not usable
as `match` patterns.

## Id-reference attributes

There are two groups:

- one id: `for`, `list`, `form`, `popovertarget`, `commandfor`,
  `aria-activedescendant`, `aria-errormessage`, `aria-details`;
- one or more ids: `aria-labelledby`, `aria-describedby`, `aria-controls`, `aria-owns`,
  `headers`, `itemref`.

Both take `#name` (`for=#new-title`, checked like `#new-title`), `# "name"` (unchecked),
`(expr)` or `[option]`. For a single-id attribute the value implements `IdRef` (an `Id`
or a reference to one); for a list attribute it implements `IdRefList` (an `Id`, `&Id`,
`&&Id`, `[Id; N]`, `&[Id; N]`, `&[Id]`, `Vec<Id>` or `&Vec<Id>`; collect an iterator
into a `Vec` first). A string literal, a missing value or a block is an error, and so is
a string value (`for=(some_str)`), reported at the expression. Id references (`#name`,
`(#a #b)`) on other attributes are errors. Attribute names compare
ASCII-case-insensitively (`For` is `for`).

## Lists of ids

A list attribute takes two or more items in parentheses, separated by whitespace, each
starting with `#`: `#name`, `# "name"` or `#(expr)` (one spliced id, an `IdRef`):

```rust
# use locksley::{Id, html};
# mod id {
#     locksley::ids! { title, subtitle, hint }
# }
# let row_error = Id::new("row-error");
let markup = html! {
    p aria-labelledby=(#title #subtitle) {}
    p aria-describedby=(#hint #(row_error) # "legacy-note") {}
};
# assert_eq!(
#     markup.into_string(),
#     concat!(
#         r#"<p aria-labelledby="title subtitle"></p>"#,
#         r#"<p aria-describedby="hint row-error legacy-note"></p>"#,
#     ),
# );
```

- The ids render in order, separated by one space (`aria-labelledby="title subtitle"`).
- After `=`, a parenthesised group whose first token is `#` is a list; any other `(..)`
  is a Rust splice (a Rust expression does not start with `#`; `attr=()` is an empty
  splice and does not parse, as in Maud). Inside the parentheses every token belongs to
  an item: `(#a b)`, `(#a, #b)` or `(#a #{x})` is a parse error.
- **`attr=#x` is exactly one id; a `#y` after it is an error** (the element's id comes
  first, see above). Its help shows the list form on a list-valued attribute, and the
  reordered element `p #y attr=#x`.
- Errors: a list on a single-id attribute (`for=(#a #b)`: "`for` takes one id, not a
  list") and a name that appears twice in one list.
- A list of one (`(#a)`, `(#(x))`) and a single `#(x)` compile, and render what `attr=#a` and
  `attr=(x)` render. `locksley check` reports them (the lints
  [`id_list_of_one`](lints.md#id_list_of_one) and
  [`spliced_id_reference`](lints.md#spliced_id_reference)).
- To add an id to a spliced list, build the list in Rust (`aria-labelledby=(list) #x`
  is the splice followed by a misplaced element id). An option `[opt]` is moved; use
  `[opt.as_ref()]` for an owned list (inside `html_lazy!` that is required).
- **An empty list omits the attribute.** A spliced list that is empty at runtime (`&[]`,
  an empty `Vec`) writes nothing, the same as `[None]`: `aria-labelledby=""` would refer
  to nothing, and without the attribute the browser falls back to the element's own
  name.
