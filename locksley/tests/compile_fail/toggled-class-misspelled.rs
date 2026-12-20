// A toggled class is checked like a literal one.
use locksley::html;

mod class {
    pub(crate) const ACTIVE: &str = "active";
}

fn main() {
    let active = true;
    let _ = html! {
        li.activ[active] {}
        li.active[active] {}
    };
}
