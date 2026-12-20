# Reference ids

Attributes that refer to other elements take ids, not strings: `for`, `list`, `form`,
`popovertarget`, `commandfor` and `aria-activedescendant`, `aria-errormessage`,
`aria-details` take one id; `aria-labelledby`, `aria-describedby`, `aria-controls`,
`aria-owns`, `headers` and `itemref` take one or more.

## A declared id

Write the id as in an element's head: `for=#email` is checked like `#email`.

```rust
use locksley::{Html, Id, html};

# mod id {
#     locksley::ids! { email, email-hint, email-error, gift-wrap, book-(u32) }
# }
pub fn email_field(error: &str, note: Option<Id>) -> Html {
    html! {
        label for=#email { "Email" }
        input #email type="email" aria-describedby=(#email-hint #email-error);
        p #email-hint { "For the receipt." }
        p #email-error { (error) }
        button type="button" popovertarget=#gift-wrap { "Gift wrap" }
        div #gift-wrap popover { "Wrapped in brown paper." }
        p aria-describedby=[note] { "Note" }
    }
}
# let html = email_field("", None).into_string();
# assert!(html.starts_with(concat!(
#     r#"<label for="email">Email</label>"#,
#     r#"<input id="email" type="email" aria-describedby="email-hint email-error">"#,
# )));
# assert!(html.ends_with("<p>Note</p>"));
# let html = email_field("", Some(locksley::id! {book-(7)})).into_string();
# assert!(html.ends_with(r#"<p aria-describedby="book-7">Note</p>"#));
```

- `attr=#x` is exactly one id.
- Two or more ids are a list in parentheses: `aria-describedby=(#email-hint #email-error)`.
  They render in order, separated by one space.
- `[option]` omits the attribute for `None`.
- Prefer native behaviour such as `popovertarget` over signals where the browser has it.

## A family member

A member of an id family is written the same way, alone and in a list:

```rust
use locksley::{Html, html};

# mod id {
#     locksley::ids! { book-(u32), book-(u32)-cover }
# }
pub struct Book {
    pub id: u32,
    pub title: &'static str,
}

pub fn book_link(book: &Book) -> Html {
    html! {
        a #book-(book.id) href="/books" { (book.title) }
        img src="/cover.jpg" alt="" aria-labelledby=(#book-(book.id) #book-(book.id)-cover);
        label for=#book-(book.id) {}
    }
}
# let html = book_link(&Book { id: 7, title: "Dune" }).into_string();
# assert!(html.contains(r#"aria-labelledby="book-7 book-7-cover""#));
```

## A computed id

A value built in Rust is a splice: `for=(row)` with an `Id` (or `&Id`), `[option]` for
an `Option`. A list attribute also takes a list value: an `Id`, `[Id; N]`, `&[Id]`,
`Vec<Id>` and references to them. Collect an iterator into a `Vec` first. An empty list
omits the attribute, as `None` does.

```rust
use locksley::{Id, html};

# mod id {
#     locksley::ids! { book-(u32) }
# }
let row = Id::new("dune-1965");
let parts: Vec<Id> = [3, 4].into_iter().map(|n| locksley::id! {book-(n)}).collect();
let none: Vec<Id> = Vec::new();
let markup = html! {
    label for=(row) {}
    div aria-owns=(parts) {}
    div aria-owns=(none) {}
};
assert_eq!(
    markup.into_string(),
    r#"<label for="dune-1965"></label><div aria-owns="book-3 book-4"></div><div></div>"#,
);
```

Inside a list, a computed item is `#(expr)`: `aria-describedby=(#email-hint #(row_error))`.
To add an id to a spliced list, build the list in Rust.

A string is never an id reference. `for="email"` and `for=(some_str)` do not compile;
use `#email`, or `Id::new(&s)` for an id from data. The unchecked escape hatch is a
quoted id, `for=# "Legacy-Id"`, with a space after `#` (Rust 2024 reserves `#"`).
