// A template literal does not lex as Rust: rustc reports the backtick before `js!` sees
// it (a macro cannot shape this error).
use locksley::js;

fn main() {
    let _ = js! { $title = `Kopie: ${title}` };
}
