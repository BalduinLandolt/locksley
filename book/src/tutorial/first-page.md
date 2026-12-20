# A first page

This tutorial builds the start of a small bookshop: a page frame, a book list, a search
form with Datastar and one JavaScript function. Each chapter adds to the last.

## Add the dependency

Locksley is not on crates.io as a stable release yet; depend on the repository, pinned
to a revision (replace `<commit>` with a commit hash, here and in later chapters):

```toml
[dependencies]
locksley = { git = "https://github.com/BalduinLandolt/locksley", rev = "<commit>" }
```

## A page

A template is the `html!` macro. It returns an `Html` value. Write one function for the
page frame, which every page handler calls with its main content:

```rust
use locksley::{DOCTYPE, Html, html};

/// The page frame; every page handler calls it with its main content.
pub fn page(title: &str, main: Html) -> Html {
    html! {
        (DOCTYPE)
        html lang="en" {
            head {
                meta charset="utf-8";
                title { (title) }
            }
            body { (main) }
        }
    }
}

let main = html! { p { "Welcome." } };
assert_eq!(
    page("Bookshop", main).into_string(),
    concat!(
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8">"#,
        "<title>Bookshop</title></head><body><p>Welcome.</p></body></html>",
    ),
);
```

- An element is its tag name, its attributes, and a body in braces. `meta charset="utf-8";`
  ends with `;` because `meta` is a void element.
- Text is a string literal. `(title)` splices a Rust value, escaped. `(main)` splices
  another template, which is already HTML and is not escaped again.

## A list of books

Control flow takes `@`: `@for`, `@if`, `@match`, `@let`.

```rust
use locksley::{Html, html};

pub struct Book {
    pub title: &'static str,
    pub author: &'static str,
}

pub fn book_list(books: &[Book]) -> Html {
    html! {
        @if books.is_empty() {
            p { "No books found." }
        } @else {
            ul {
                @for book in books {
                    li { (book.title) " by " (book.author) }
                }
            }
        }
    }
}

let books = [Book { title: "Dune", author: "Frank Herbert" }];
assert_eq!(
    book_list(&books).into_string(),
    "<ul><li>Dune by Frank Herbert</li></ul>",
);
assert_eq!(book_list(&[]).into_string(), "<p>No books found.</p>");
```

A splice escapes its value, so a title such as `<Dune>` renders as `&lt;Dune&gt;`.

Next: [Classes and ids](classes-and-ids.md) gives the list a class and an id, both
checked by the compiler.
