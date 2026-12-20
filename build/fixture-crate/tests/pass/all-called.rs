#![deny(dead_code)]

use locksley::{Signals, js};

#[derive(Signals)]
struct PageSignals {
    menu_x: i64,
}

mod signal {
    pub(crate) use super::page_signals::*;
}

mod action {
    include!(locksley_build_fixture::stubs_path!());
}

fn main() {
    assert_eq!(js! { @pressStart() }.to_string(), "@pressStart()");
    assert_eq!(js! { @pressReleased() }.to_string(), "@pressReleased()");
    assert_eq!(js! { $menu_x = @anchorLeft() }.to_string(), "$menu_x = @anchorLeft()");
    assert_eq!(js! { @menuLeft($menu_x) }.to_string(), "@menuLeft($menu_x)");
    let _ = js! { @eightArguments(1, 2, 3, $menu_x, "e", "f", true, null) };
    let _ = PageSignals { menu_x: 0 }.menu_x;
}
