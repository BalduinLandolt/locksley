//! The axum integration (feature `axum`): `Html` is a `text/html` response.

use axum_core::response::IntoResponse;
use http::{StatusCode, header};
use http_body_util::BodyExt;
use locksley::html;

#[tokio::test]
async fn html_is_an_html_response() {
    let name = "<Lyra>";
    let template = html! { p { "Hi, " (name) "!" } };
    let expected = template.clone().into_string();

    let response = template.into_response();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers().get(header::CONTENT_TYPE),
        Some(&header::HeaderValue::from_static(
            "text/html; charset=utf-8"
        ))
    );
    let body = response
        .into_body()
        .collect()
        .await
        .expect("the body is readable")
        .to_bytes();
    assert_eq!(body, expected.as_bytes());
    assert_eq!(body, "<p>Hi, &lt;Lyra&gt;!</p>".as_bytes());
}
