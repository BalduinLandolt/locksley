// With the feature `strict-values`, `js!`'s `#(expr)` takes an `Id`, not a string.
use locksley::js;

fn main() {
    let name = String::from("row-1");
    let _ = js! { #(name) };
    let _ = js! { #("literal") };
}
