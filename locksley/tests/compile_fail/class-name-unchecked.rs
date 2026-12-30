// Names outside the naming rule must be quoted.
use locksley::html;

fn main() {
    let _ = html! {
        p.Foo {}
        p._foo {}
        p.md:flex {}
        p.foo-"bar" {}
        p #Big {}
    };
}
