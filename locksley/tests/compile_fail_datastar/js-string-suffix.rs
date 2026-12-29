// A string literal with a suffix in `js!`: a value and a quoted id.
use locksley::js;

fn main() {
    let _ = js! { "a"b == "c" };
    let _ = js! { # "Name"b };
}
