// Without the feature `strict-values`, `js!` ids may be strings.
use locksley::js;

fn main() {
    let name = String::from("row-1");
    let _ = js! { #(name) };
}
