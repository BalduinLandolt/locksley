//! What is left to do by hand, without the feature `datastar`.

use maud::{Markup, html, html as markup};

fn errors(on: bool, name: &str) -> Markup {
    locksley::html! {
        p.b class={ "a " (name) } {}
        p.{ "a "b (name) } {}
        p id="a b" {}
        p.a class="b" {}
        button onclick=(name) data-show="$open" data-Theme="x" {}
        input value="x"required;
        p.fixed title="kept" {}
    }
}

fn no_order(on: bool) -> Markup {
    html! { p aria-labelledby=#a #b data-x:y .card {} }
}

fn does_not_parse() -> Markup {
    html! { p #a #b {} }
}

fn parentheses() -> Markup {
    html!(p { "x" })
}

fn renamed() -> Markup {
    markup! { p {} }
}

fn nested_that_cannot_be_converted() -> Markup {
    html! { p id="a" { (html![b {}]) } }
}

fn not_visible() -> Markup {
    super::html! { p id="a" {} }
}

fn an_argument(title: &str) -> Markup {
    layout!(title, locksley::html! { p #a { (vec![locksley::html! { b ."Wide" {} }]) } })
}

fn tabs() -> Markup {
	locksley::html! { p #a {} }
}

mod new {
    use locksley::html;

    fn around() -> locksley::Html {
        html! { p.Typo { (locksley::html! { b #a {} }) } }
    }
}

macro_rules! row {
    ($text:expr) => {
        maud::html! { p id="a" { ($text) } }
    };
}
