// `id="..."` and `class="..."` with a string literal would bypass the checks.
use locksley::html;

fn main() {
    let _ = html! {
        p id="page-title" {}
        p class="list-pane active" {}
        p class="md:flex" {}
    };
}
