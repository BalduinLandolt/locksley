# The `strict-values` feature

By default an element's `#(expr)`, the block form `#{ .. }` and `js!`'s `#(expr)`
accept a string as well as an `Id`, as Maud does, and URL attributes (`href`, `src`,
`action`, `formaction`, `xlink:href`) take any text, checked when rendered. An application
that wants only ids and routes turns on the feature `strict-values`:

```toml
[dependencies]
locksley = { git = "https://github.com/BalduinLandolt/locksley", rev = "<commit>", features = ["strict-values"] }
```

Then those three forms take an `Id` only (a declared id, a family member or
`Id::new(&s)`), and each other value is a compile error that names the feature, the fix
and an example. URL attributes take only a string literal (scheme-checked at compile
time) or a typed route: a `locksley::js::Route` (every axum-extra `TypedPath` with the
feature `axum`, or an app type that implements `Route`, see [Use routes from any
router](../how-to/routes.md)). `&R` and `&&R` of a route `R` count as the route; another
pointer (`&mut R`, `Box<R>`) is dereferenced: `href=(*r)`. A `String`, a `&str`, a
number and a block value (other than a block of only literals) do not compile. `Route`
exists only with the feature `datastar`; without it, URL attributes take literals only.
The quoted name, `"href"=(x)`, stays unchecked.

**For applications only.** A library built on Locksley must not enable it: Cargo unifies
features across a build, so it would bind every user of the library.

These compile with and without the feature:

```rust
use locksley::{Id, html};

# mod id {
#     locksley::ids! { book-(u32) }
# }
let slug = String::from("dune-1965");
let book = 7;
let markup = html! {
    p #book-(book) {}
    p #(Id::new(&slug)) {}
};
assert_eq!(markup.into_string(), r#"<p id="book-7"></p><p id="dune-1965"></p>"#);
```

A URL attribute takes a literal or a route type either way (`Route` needs the feature
`datastar`; without `strict-values` any displayable value also compiles):

```rust
use std::fmt;

struct BookPage(u32);

impl fmt::Display for BookPage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "/books/{}", self.0)
    }
}

impl locksley::js::Route for BookPage {}

fn link(page: &BookPage) -> locksley::Html {
    locksley::html! { a href=(page) {} a href="/books" {} }
}

let markup = link(&BookPage(7));
assert_eq!(markup.into_string(), r#"<a href="/books/7"></a><a href="/books"></a>"#);
```

Each of the following is an error under `strict-values` (and compiles without it):

```rust,compile_fail
// error under strict-values: a string as an element id
let book = 7;
let markup = locksley::html! { p #(format!("book-{book}")) {} };
```

```rust,compile_fail
// error under strict-values: the block form of an element id
let book = 7;
let markup = locksley::html! { p #{ "book-" (book) } {} };
```

```rust,compile_fail
// error under strict-values: a string as a URL
let url = String::from("/books");
let markup = locksley::html! { a href=(url) {} };
```

```rust,compile_fail
// error under strict-values: the block form of a URL
let id = 7;
let markup = locksley::html! { a href={ "/books/" (id) } {} };
```

```rust,compile_fail
// error under strict-values: a string as an id in `js!`
let target = "book-7";
let value = locksley::js! { #(target) };
```

The examples on this page are tested with the feature on (`cargo test --doc -p
locksley-book-tests --features strict-values`); the rest of the book shows the permissive
default.
