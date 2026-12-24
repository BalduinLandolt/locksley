#![allow(dead_code)]

use locksley::{Signals, js};

#[derive(Signals)]
struct PageSignals {
    menu_x: i64,
    title: String,
}

mod signal {
    pub(crate) use super::page_signals::*;
}

/// Stubs of app JS functions, in the shape `js_stubs!` expands to.
#[allow(non_snake_case)]
mod action {
    use locksley::js::{Arg, Call, Num, Stmts, Str};

    pub fn pressStart() -> Call<Stmts> {
        Call::new("pressStart", [])
    }

    pub fn menuLeft(x: impl Arg<Num>) -> Call<Str> {
        Call::new("menuLeft", [x.into_arg()])
    }
}

struct Panel;

fn main() {
    // An unknown function.
    let _ = js! { @pressStrat() };
    // Wrong arity.
    let _ = js! { @menuLeft() };
    // A wrong argument kind.
    let _ = js! { @menuLeft($title) };
    // `@get` states its signals.
    let _ = js! { @get(Panel) };
    // A route is a `Route`.
    let _ = js! { @post(Panel) };
    // A reference to another type is not one either.
    let _ = js! { @post(&Panel) };
}
