use locksley::js;

fn main() {
    // No unary minus: a negative number comes from Rust.
    let _ = js! { $count == -1 };
    // Beyond 2^53 a JavaScript number is not exact.
    let _ = js! { $count == 9007199254740993 };
    // A float literal beyond what a JavaScript number holds.
    let _ = js! { $ratio == 1e400 };
}
