# Declare ids and id families

## Fixed ids

Declare ids with `ids!` in a module named `id`, in scope where the templates are
written (`use` works):

```rust
mod id {
    locksley::ids! {
        /// The cart; responses replace it.
        cart,
        cart-total,
        search,
    }
}
# assert_eq!(id::CART_TOTAL.to_string(), "cart-total");
```

Each entry becomes `pub(crate) const CART_TOTAL: Id<'static>`. Names match
`[a-z][a-z0-9_-]*`; a `_` is a middle dot in the constant (`main_nav` is `id::MAIN·NAV`, see
[Name a class in Rust code](classes-from-css.md#name-a-class-in-rust-code)). Entries may
carry doc comments. A declared id no template uses is a
`dead_code` warning, so remove ids together with their markup.

## Id families

An id built from a record is a family: a name with typed holes, declared in the same
`ids!`.

```rust
mod id {
    locksley::ids! {
        /// A book row, `book-7`.
        book-(u32),
        book-(u32)-cover,
        shelf-(&'static str)-(u32),
    }
}
# use locksley::html;
# let (book, shelf) = (7, "new");
# let markup = html! {
#     li #book-(book) { img #book-(book)-cover src="/7.jpg"; }
#     div #shelf-(shelf)-(book) {}
# };
# assert_eq!(
#     markup.into_string(),
#     concat!(
#         r#"<li id="book-7"><img id="book-7-cover" src="/7.jpg"></li>"#,
#         r#"<div id="shelf-new-7"></div>"#,
#     ),
# );
```

A template writes the hole with a value: `#book-(book.id)` renders `book-7`. The same
form works in id references (`for=#book-(book.id)`), in id lists and in `js!`.

- A name is literal parts and holes, starting with a literal part, joined by single `-`,
  without `_`.
  No two holes are side by side. At most four holes.
- A hole is an integer type of up to 64 bits (written in decimal) or `&'static str`, a
  key from the code (a constant), never from data. An empty key or one with whitespace
  panics when the id is made.
- The literal in a template must have the shape of a declared family (`book-(u32)` and
  `book-(u8)` are the same shape; the hole's type is the family's), so a misspelt or
  undeclared family does not compile.

Take the id from the record, never from a loop index: a morph matches elements by id.

## An id in Rust code

Outside a template, `id!{..}` makes the `Id` of a family member; a fixed id is its
constant (`id::CART`):

```rust
use locksley::{Id, id};

# mod id {
#     locksley::ids! { book-(u32)-cover }
# }
pub fn cover(book: u32) -> Id<'static> {
    id! {book-(book)-cover}
}
# assert_eq!(cover(7).to_string(), "book-7-cover");
```

Write `id!` with braces. rustfmt rewrites `id!(..)` and `id![..]` to
`book - (book) - cover`; it leaves braces alone (in plain Rust code it writes
`id! {..}` with a space, the same call). `id!{..}` is an expression:
`id!{..}.to_string();` at the start of a statement does not parse; write
`let x = id!{..};` first.

## An id from data

An id that no family describes, such as one from a database, is `Id::new(&s)`. It does
not allocate. `Id::new` rejects an empty id and one with whitespace: at compile time in a
`const`, with a panic at runtime.

```rust
use locksley::Id;

let slug = String::from("dune-1965");
let anchor = Id::new(&slug);
assert_eq!(anchor.to_string(), "dune-1965");
```

## Compare and print ids

`Id` is `Copy` and has no `as_str`: a family member has no single string without
allocating, so use `Display` (`to_string()`). `Display`, `Eq` and `Hash` go by the
rendered text, so a family member equals the `Id::new` of the same text. `Id` constants
are not `match` patterns; compare with `==`.

```rust
# mod id {
#     locksley::ids! { book-(u32) }
# }
use locksley::{Id, id};

assert!(id! {book-(7)} == Id::new("book-7"));
```
