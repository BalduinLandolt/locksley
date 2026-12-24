// A reference to a route is taken where the route is, also for an app that implements
// `Route` for the reference itself.
use std::fmt;

use axum_extra::routing::TypedPath;
use locksley::{Html, html, js, js::Route};
use serde::Deserialize;

struct Href(String);

impl fmt::Display for Href {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Route for Href {}

struct BothWays;

impl fmt::Display for BothWays {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("/both")
    }
}

impl Route for BothWays {}
impl Route for &BothWays {}

#[derive(TypedPath, Deserialize)]
#[typed_path("/books/{id}")]
struct BookPage {
    id: u32,
}

fn links(href: &Href, page: &BookPage, both: &BothWays) -> Html {
    html! {
        a href=(href) {}
        a href=(&href) {}
        a href=[Some(href)] {}
        a href=(page) {}
        a href=[Some(&page)] {}
        a href=(both) {}
        a href=(&both) {}
        a href=(*both) {}
    }
}

fn generic<R: Route>(route: &R, dynamic: &dyn Route) -> Html {
    html! {
        a href=(route) {}
        a href=[Some(&route)] {}
        a href=(dynamic) {}
        button data-on:click=js!{ @post(route) } {}
    }
}

fn actions(href: &Href, page: &BookPage, both: &BothWays) {
    let _ = js! { @get(href, signals = none) };
    let _ = js! { @post(&href) };
    let _ = js! { @put(page) };
    let _ = js! { @patch(&page) };
    let _ = js! { @delete(both) };
    let _ = js! { @delete(&both) };
}

/// Other pointers are dereferenced.
fn pointers(boxed: &Box<Href>, unique: &mut Href) -> Html {
    let _ = js! { @post(**boxed) };
    html! {
        a href=(**boxed) {}
        a href=(*unique) {}
    }
}

fn closures(href: &Href) {
    let link = |href: &Href| html! { a href=(href) {} };
    let post = |href: &Href| js! { @post(href) };
    let _ = (link(href), post(href));
    let _ = Some(href).map(|href| html! { a href=(href) {} });
}

fn main() {
    let href = Href(String::from("/a"));
    let page = BookPage { id: 7 };
    let _ = links(&href, &page, &BothWays);
    let _ = generic(&href, &page);
    closures(&href);
    let _ = pointers(&Box::new(Href(String::from("/b"))), &mut Href(String::from("/c")));
    actions(&href, &page, &BothWays);
}
