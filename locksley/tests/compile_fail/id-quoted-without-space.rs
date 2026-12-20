// A quoted id keeps a space after `#`: Rust 2024 reserves `#"` (guarded strings), so
// `#"x"` does not lex. The escape hatch is `# "x"`.
use locksley::html;

fn main() {
    let _ = html! {
        p #"Legacy-Note" {}
        label for=#"Legacy-Note" {}
    };
}
