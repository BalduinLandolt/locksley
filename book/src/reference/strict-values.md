# The `strict-values` feature

By default an element's `#(expr)`, the block form `#{ .. }` and `js!`'s `#(expr)`
accept a string as well as an `Id`, as Maud does. An application that wants only ids
turns on the feature `strict-values`:

```toml
[dependencies]
locksley = { git = "https://github.com/BalduinLandolt/locksley", rev = "<commit>", features = ["strict-values"] }
```

Then those three forms take an `Id` only (a declared id, a family member or
`Id::new(&s)`), and each other value is a compile error that names the feature, the fix
and an example.

**For applications only.** A library built on Locksley must not enable it: Cargo unifies
features across a build, so it would bind every user of the library. Later value checks
that need types reuse the feature.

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
// error under strict-values: a string as an id in `js!`
let target = "book-7";
let value = locksley::js! { #(target) };
```

The examples on this page are tested with the feature on (`cargo test --doc -p
locksley-book-tests --features strict-values`); the rest of the book shows the permissive
default.
