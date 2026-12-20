use locksley::js;

fn main() {
    // Arithmetic and string concatenation.
    let _ = js! { $menu_x + 8 };
    // Arrow functions.
    let _ = js! { $f = (x) => x };
    // `new` and the other JavaScript keywords.
    let _ = js! { new Date() };
    // Regular expressions.
    let _ = js! { $pop == /^x/ };
    // Increments and compound assignments.
    let _ = js! { $count++ };
}
