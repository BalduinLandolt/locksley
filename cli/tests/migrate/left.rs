//! What is left to do by hand, without the feature `datastar`.

use maud::{Markup, html, html as markup};

fn errors(on: bool, name: &str) -> Markup {
    html! {
        p.b class={ "a " (name) } {}
        p class={ "a "b (name) } {}
        p id="a b" {}
        p .a class="b" {}
        button onclick=(name) data-show="$open" data-Theme="x" {}
        input value="x"required;
        p title="kept" class="fixed" {}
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
    layout!(title, html! { p id="a" { (vec![html! { b.Wide {} }]) } })
}

fn tabs() -> Markup {
	html! { p id="a" {} }
}

mod new {
    use locksley::html;

    fn around() -> locksley::Html {
        html! { p.Typo { (maud::html! { b id="a" {} }) } }
    }
}

macro_rules! row {
    ($text:expr) => {
        maud::html! { p id="a" { ($text) } }
    };
}
