// Datastar reads the nonce from the page's root element only.
use locksley::html;

fn main() {
    let nonce = "n0nce";
    let _ = html! {
        html {
            body data-nonce=(nonce) {}
        }
    };
}
