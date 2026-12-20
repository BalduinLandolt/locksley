use locksley::js;

fn main() {
    let trigger = "row-more-12";
    let _ = js! { document.getElementById(trigger).focus() };
    let _ = js! { $menu_x = Math.round(evt.clientX) };
}
