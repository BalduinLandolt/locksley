// With the feature `strict-values`, `js!`'s `#(expr)` takes an `Id`, not a string.
use locksley::{js, js::Route};

struct Save;

impl std::fmt::Display for Save {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("/save")
    }
}

impl Route for Save {}

fn main() {
    let name = String::from("row-1");
    let _ = js! { #(name) };
    let _ = js! { #("literal") };
    let _ = js! { @post(Save, form = #(name)) };
}
