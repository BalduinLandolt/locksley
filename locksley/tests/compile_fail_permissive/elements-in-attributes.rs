// Derived from maud-0.28.0/tests/warnings/elements-in-attributes.rs.
use locksley::html;

fn main() {
    html! {
        a href={ b {} } {}
    };

    html! {
        a href=.pinkie-pie {} {}
    };

    html! {
        a .{ b {} } {}
    };

    html! {
        a #{ b {} } {}
    };

    html! {
        @if true {
        } @else if true {
        } @else {
            a href={ b #if-else {} } {}
        }
    };

    html! {
        @for _ in 0..10 {
            a href={ b #for {} } {}
        }
    };

    html! {
        @while false {
            a href={ b #while {} } {}
        }
    };

    html! {
        @match () {
            () => a href={ b #match {} } {}
        }
    };
}
