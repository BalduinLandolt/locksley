use locksley::js;

fn main() {
    let _ = js! { evt.target == "x" };
    let _ = js! { el.click() };
    let _ = js! { el.focus };
    let _ = js! { $title.toUpperCase() };
}
