// Names outside the naming rule must be quoted.
use locksley::html;

fn main() {
    let _ = html! {
        p.Foo {}
        p.foo_bar {}
        p.md:flex {}
        p.foo-"bar" {}
        p #Big {}
    };
}
