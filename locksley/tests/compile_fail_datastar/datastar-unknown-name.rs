// Unknown Datastar names are errors with a did-you-mean and the quoted escape hatch.
use locksley::html;

fn main() {
    let x = 1;
    let _ = html! {
        p data-txt=(x) {}
        button data-on-click=(x) {}
        p data-foo=(x) {}
        div data-on-intersct__once__window=(x) {}
        p data-txt:x__once=(x) {}
        button data-onn=(x) {}
        html data-theme=(x) {}
    };
}
