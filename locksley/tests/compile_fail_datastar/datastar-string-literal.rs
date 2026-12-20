// Datastar values are typed: string literals do not compile.
use locksley::html;

fn main() {
    let _ = html! {
        p data-show="$open" {}
        input data-bind="title";
        div data-signals="{}" {}
        html data-nonce="abc" {}
        button data-on:click="x" {}
        div data-signals:open="x" {}
    };
}
