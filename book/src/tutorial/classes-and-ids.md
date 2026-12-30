# Classes and ids

In Maud, `.cover` and `#cart` are plain text. In Locksley, a literal class or id refers
to a constant, so a name that does not exist is a compile error.

## The `class` module

`.book-list` refers to `class::BOOK_LIST` in a module named `class` that is in scope
where the template is written. The constant's name is the class name in upper case with
`-` replaced by `_`. An app generates this module from its CSS
([Generate the `class` module from CSS](../how-to/classes-from-css.md) also covers names with
`_`, such as `.card__title`); for now, write it by hand:

```rust
mod class {
    pub(crate) const BOOK_LIST: &str = "book-list";
    pub(crate) const SOLD_OUT: &str = "sold-out";
}
# use locksley::html;
# let sold_out = true;
# let markup = html! { ul.book-list { li.sold-out[sold_out] { "Dune" } } };
# assert_eq!(
#     markup.into_string(),
#     r#"<ul class="book-list"><li class="sold-out">Dune</li></ul>"#,
# );
```

## The `id` module

Ids are declared with `ids!` in a module named `id`:

```rust
mod id {
    locksley::ids! {
        /// The list of books; a later response replaces it.
        book-list,
        search,
    }
}
# assert_eq!(id::BOOK_LIST.to_string(), "book-list");
```

`#book-list` in a template is `id::BOOK_LIST`.

## Use them

```rust
use locksley::{Html, html};

# mod class {
#     pub(crate) const BOOK_LIST: &str = "book-list";
#     pub(crate) const SOLD_OUT: &str = "sold-out";
# }
# mod id {
#     locksley::ids! { book-list, search }
# }
pub struct Book {
    pub title: &'static str,
    pub sold_out: bool,
}

pub fn book_list(books: &[Book]) -> Html {
    html! {
        label for=#search { "Search" }
        input #search type="search" name="q";
        ul #book-list.book-list {
            @for book in books {
                li.sold-out[book.sold_out] { (book.title) }
            }
        }
    }
}

let books = [Book { title: "Dune", sold_out: true }];
assert_eq!(
    book_list(&books).into_string(),
    concat!(
        r#"<label for="search">Search</label><input id="search" type="search" name="q">"#,
        r#"<ul class="book-list" id="book-list"><li class="sold-out">Dune</li></ul>"#,
    ),
);
```

- The `#id` and `.class`es come right after the tag, before the named attributes.
- `.sold-out[book.sold_out]` is a toggled class: it is there when the condition holds.
- `for=#search` is an id reference: `for` takes an id, checked like `#search`.

A misspelt class is rustc's "cannot find value" error at the name:

```rust,compile_fail
# mod class {
#     pub(crate) const BOOK_LIST: &str = "book-list";
# }
let markup = locksley::html! { ul.book-lsit {} };
```

So is an undeclared id, and a declared id or class no template uses is a `dead_code`
warning. Remove them together with their markup.

Next: [A Datastar form](datastar-form.md) turns the search field into a live search.
