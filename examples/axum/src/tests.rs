//! Requests to the router, without a socket and without a browser.

use axum::{body::Body, http::Request};
use http_body_util::BodyExt;
use tower::ServiceExt;

use super::*;

/// Sends a request and returns the answer with its text.
async fn send(app: &Router, request: Request<Body>) -> (Response<()>, String) {
    let response = app.clone().oneshot(request).await.expect("infallible");
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    let (parts, body) = response.into_parts();
    let bytes = body.collect().await.expect("a body").to_bytes();
    let text = String::from_utf8(bytes.to_vec()).expect("UTF-8");
    (Response::from_parts(parts, ()), text)
}

async fn get(app: &Router, path: &str) -> (StatusCode, String) {
    let request = Request::get(path).body(Body::empty()).expect("a request");
    let (response, text) = send(app, request).await;
    assert_eq!(
        response.headers()[header::CONTENT_TYPE],
        "text/html; charset=utf-8"
    );
    (response.status(), text)
}

/// A form as Datastar sends it.
async fn post(app: &Router, path: &str, fields: &'static str) -> (StatusCode, String) {
    let request = form(path).header("Datastar-Request", "true");
    let (response, text) = send(app, request.body(fields.into()).expect("a request")).await;
    (response.status(), text)
}

/// A form on `/books/1` as a browser sends it by itself; returns where the answer leads.
async fn post_plain(app: &Router, path: &str, fields: &'static str) -> String {
    let request = form(path).header(header::REFERER, "/books/1");
    let request = request.body(fields.into()).expect("a request");
    let (response, _) = send(app, request).await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER, "{path} {fields}");
    let location = response.headers()[header::LOCATION].to_str();
    location.expect("a path").to_owned()
}

fn form(path: &str) -> axum::http::request::Builder {
    Request::builder()
        .method(Method::POST)
        .uri(path)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
}

const REGION: &str = r#"<section id="cart""#;
const EMPTY: &str = "The cart is empty.";
const TWO: &str = "2 x Middlemarch";

#[tokio::test]
async fn pages() {
    let app = app();
    for (path, status, title) in [
        ("/", 200, "Books"),
        ("/books/1", 200, "Middlemarch"),
        ("/thanks", 200, "Thank you"),
        ("/books/9", 404, "Not found"),
        ("/books/abc", 404, "Not found"),
        ("/order", 404, "Not found"),
        ("/other", 404, "Not found"),
    ] {
        let (answered, page) = get(&app, path).await;
        assert_eq!(answered, status, "{path}");
        assert!(page.starts_with("<!DOCTYPE html>"), "{page}");
        assert!(page.contains(&format!("<h1>{title}</h1>")), "{page}");
        assert!(page.contains(REGION), "{page}");
    }
    let (status, region) = get(&app, "/cart").await;
    assert_eq!(status, 200);
    assert!(region.starts_with(REGION), "{region}");
}

#[tokio::test]
async fn datastar_is_the_pinned_release() {
    // `just datastar-extract <version>` writes these facts of the release.
    let hash = include_str!("../../../syntax/tests/data/datastar.facts")
        .lines()
        .find_map(|line| line.strip_prefix("integrity "))
        .expect("the hash of Datastar's bundle");
    let version = locksley::datastar::VERSION;
    let url = format!(
        "https://cdn.jsdelivr.net/gh/starfederation/datastar@v{version}/bundles/datastar.js"
    );
    let (_, page) = get(&app(), "/").await;
    for line in [
        format!(r#""datastar": "{url}""#),
        format!(r#""{url}": "{hash}""#),
    ] {
        assert!(page.contains(&line), "no {line} in {page}");
    }
}

/// The compiler checks the routes, but not that a handler reads what a form sends.
#[tokio::test]
async fn forms_send_what_the_handlers_read() {
    let app = app();
    post(&app, "/cart/1", "quantity=2").await;
    let page = get(&app, "/books/1").await.1.replace("&quot;", "'");
    let cart_action = "@post('/cart/1', {contentType: 'form', retryMaxCount: 3})";
    let order_action = "@post('/order', {contentType: 'form', retry: 'never'})";
    // The first form is in the page, the second in the cart.
    for (path, action, forms) in [("/cart/1", cart_action, 2), ("/order", order_action, 1)] {
        let form = format!(
            r#"<form method="post" action="{path}" data-indicator="_busy" data-on:submit="if (!$_busy) {{ {action} }}">"#
        );
        assert_eq!(page.matches(&form).count(), forms, "{form} in {page}");
    }
    for field in [
        r#"<select id="quantity" name="quantity"><option>1</option><option selected>2</option>"#,
        r#"<button name="quantity" value="0""#,
        r#"<input id="name" name="name""#,
    ] {
        assert!(page.contains(field), "{field} in {page}");
    }
    let button = r#"data-attr:aria-disabled="String($_busy)""#;
    assert_eq!(page.matches(button).count(), 3, "{page}");
}

/// No test runs a browser. This one notices a function that is not connected.
#[tokio::test]
async fn the_page_uses_the_functions_of_the_script() {
    let app = app();
    post(&app, "/cart/1", "quantity=2").await;
    let page = get(&app, "/").await.1.replace("&quot;", "'");
    for attribute in [
        r#"data-on:datastar-fetch="$_problem = @requestProblem($_problem); @keepFocus('cart')""#,
        r#"data-on:datastar-fetch__debounce.5s="if ($_busy) {"#,
        r#"data-text="$_problem""#,
        r#"data-on:click="if (@isSecondClick()) { evt.preventDefault() }""#,
        r#"data-on:pageshow__window="if (!$_busy && @isKeptPage()) { @get('/cart', "#,
    ] {
        assert!(
            page.replace("&amp;", "&").contains(attribute),
            "{attribute} in {page}"
        );
    }
    let script = include_str!("app.js");
    let (_, registered) = script.split_once("const ACTIONS = {").expect("the list");
    let (registered, _) = registered.split_once('}').expect("its end");
    let registered: Vec<&str> = registered.split(',').map(str::trim).collect();
    let exported: Vec<&str> = script
        .split("\nexport function ")
        .skip(1)
        .filter_map(|rest| rest.split('(').next())
        .collect();
    assert_eq!(registered, exported);
}

#[tokio::test]
async fn cart() {
    let app = app();
    let (status, answer) = post(&app, "/cart/1", "quantity=2").await;
    assert_eq!(status, 200);
    assert!(answer.starts_with(REGION), "{answer}");
    assert!(answer.contains(TWO), "{answer}");
    assert!(get(&app, "/").await.1.contains(TWO));

    let (_, answer) = post(&app, "/cart/1", "quantity=0").await;
    assert!(answer.contains(EMPTY), "{answer}");

    for (path, fields) in [("/cart/1", "quantity=6"), ("/cart/9", "quantity=1")] {
        assert_eq!(post(&app, path, fields).await.0, 422, "{path} {fields}");
    }
    assert!(get(&app, "/cart").await.1.contains(EMPTY));
}

#[tokio::test]
async fn order() {
    let app = app();
    let (_, answer) = post(&app, "/order", "name=Dorothea").await;
    assert!(answer.contains(EMPTY), "{answer}");

    post(&app, "/cart/1", "quantity=2").await;
    assert_eq!(post(&app, "/order", "name=+").await.0, 422);
    assert!(get(&app, "/cart").await.1.contains(TWO));

    let (status, answer) = post(&app, "/order", "name=Dorothea").await;
    assert_eq!(status, 200);
    assert!(answer.starts_with(REGION), "{answer}");
    assert!(answer.contains("Thank you."), "{answer}");
    assert!(get(&app, "/cart").await.1.contains(EMPTY));
}

#[tokio::test]
async fn forms_work_without_javascript() {
    let app = app();
    assert_eq!(post_plain(&app, "/cart/1", "quantity=2").await, "/books/1");
    assert!(get(&app, "/").await.1.contains(TWO));
    assert_eq!(post_plain(&app, "/order", "name=Dorothea").await, "/thanks");
    assert!(get(&app, "/thanks").await.1.contains(EMPTY));
    assert_eq!(
        post_plain(&app, "/order", "name=Dorothea").await,
        "/books/1"
    );
}

/// The `class` module is written by hand: the stylesheet has every class of the pages and of
/// the answers.
#[tokio::test]
async fn classes_are_in_the_stylesheet() {
    let app = app();
    let mut pages = String::new();
    for path in ["/", "/books/1", "/thanks", "/other"] {
        pages += &get(&app, path).await.1;
    }
    pages += &post(&app, "/cart/1", "quantity=2").await.1;
    pages += &post(&app, "/order", "name=Dorothea").await.1;
    let classes: Vec<&str> = pages
        .split("class=\"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .flat_map(str::split_whitespace)
        .collect();
    assert!(!classes.is_empty());
    let style = include_str!("style.css");
    for class in classes {
        assert!(style.contains(&format!(".{class} {{")), "{class}");
    }
}
