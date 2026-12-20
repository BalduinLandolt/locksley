// Two independent errors in one template: both are reported (Maud stops at the first).
use locksley::html;

fn main() {
    let name = "Lyra";
    let _ = html! {
        p { (name) }
        a (name)="about:blank" {}
        p { "between" }
        p { div href=.pinkie-pie {} }
        p { (name) }
    };
}
