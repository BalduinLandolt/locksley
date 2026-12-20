#![allow(dead_code)]

use locksley::js;

mod action {
    include!(locksley_build_fixture::stubs_path!());
}

fn main() {
    let _ = js! { @menuLeft() };
    let _ = js! { @pressStart(1) };
}
