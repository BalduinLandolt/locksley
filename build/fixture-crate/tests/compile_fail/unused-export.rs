#![deny(dead_code)]

use locksley::js;

mod action {
    include!(locksley_build_fixture::stubs_path!());
}

fn main() {
    // `menuLeft` is never called.
    let _ = js! { @pressStart() };
    let _ = js! { @pressReleased() };
    let _ = js! { @anchorLeft() };
    let _ = js! { @eightArguments(1, 2, 3, 4, "e", "f", true, null) };
}
