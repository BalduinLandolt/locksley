//! Values and literals directly inside `script` and `style`, where the browser decodes no
//! entities.

use std::{collections::BTreeMap, sync::Arc};

use locksley::{Html, Trusted, html, html_lazy, json};

/// Ends a `script` or a `style`, or adds an element, wherever it is written unescaped.
const HOSTILE: &str = "'\"</script></style></noscript><!--<script><img src=x onerror=alert(1)>";

/// The text between the start tag and the end tag of the only element in `html`.
fn body(html: &str) -> &str {
    let start = html.find('>').expect("a start tag") + 1;
    let end = html.rfind("</").expect("an end tag");
    &html[start..end]
}

#[test]
fn json_keeps_its_value() {
    #[derive(serde::Serialize)]
    struct Book<'a> {
        title: &'a str,
        price: f64,
        tags: Vec<&'a str>,
    }

    let book = Book {
        title: HOSTILE,
        price: 9.5,
        tags: vec!["a & b", "é"],
    };
    let result = html! { script type="application/json" { (json(&book)) } }.into_string();
    let body = body(&result);
    assert!(!body.contains(['<', '>', '&', '\'']), "{body}");
    assert!(!body.replace("\\/", "").contains('/'), "{body}");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(body).expect("valid JSON"),
        serde_json::json!({ "title": HOSTILE, "price": 9.5, "tags": ["a & b", "é"] })
    );
}

#[test]
fn json_in_javascript() {
    let (name, tags) = ("Ada \"A\"", ["x", "y"]);
    assert_eq!(
        html! { script { "let n = " (json(name)) ", t = " (json(tags)) ";" } }.into_string(),
        r#"<script>let n = "Ada \"A\"", t = ["x","y"];</script>"#
    );
}

#[test]
fn json_stays_in_a_comment_or_a_regular_expression() {
    let block = "*/alert(1)//";
    assert_eq!(
        html! { script { "/* " (json(block)) " */" } }.into_string(),
        r#"<script>/* "*\/alert(1)\/\/" */</script>"#
    );
    let line = "\u{2028}alert(1)\u{2029}\n\r";
    assert_eq!(
        html! { script { "// " (json(line)) } }.into_string(),
        r#"<script>// "\u2028alert(1)\u2029\n\r"</script>"#
    );
    let regex = r"/.source;alert(1)//\/";
    assert_eq!(
        html! { script { "s.match(/" (json(regex)) "/)" } }.into_string(),
        r#"<script>s.match(/"\/.source;alert(1)\/\/\\\/"/)</script>"#
    );
    for text in [block, line, regex] {
        let result = html! { script { (json(text)) } }.into_string();
        assert_eq!(
            serde_json::from_str::<String>(body(&result)).expect("valid JSON"),
            text
        );
    }
}

#[test]
fn json_is_one_line() {
    let raw: Box<serde_json::value::RawValue> =
        serde_json::from_str("[\"a\",\r\n\"b\"]").expect("valid JSON");
    assert_eq!(
        html! { script { "// " (json(raw)) } }.into_string(),
        r#"<script>// ["a",  "b"]</script>"#
    );
}

#[test]
fn json_keeps_an_escaped_slash() {
    let raw: Box<serde_json::value::RawValue> =
        serde_json::from_str(r#""a\/b/\\/""#).expect("valid JSON");
    assert_eq!(
        html! { script { (json(raw)) } }.into_string(),
        r#"<script>"a\/b\/\\\/"</script>"#
    );
}

#[test]
#[should_panic(expected = "`locksley::json`: the value does not serialize")]
fn json_panics_when_serializing_fails() {
    let _ = json(BTreeMap::from([(vec![1], 1)]));
}

#[test]
fn numbers_and_booleans() {
    let (width, offset, ratio, open) = (3_u8, -4_i64, 1.5_f32, true);
    assert_eq!(
        html! {
            style { "a{width:" (width) "px;left:" (offset) "px;flex:" (ratio) "}" }
            script { "f(" (open) "," (offset) ")" }
        }
        .into_string(),
        "<style>a{width:3px;left:-4px;flex:1.5}</style><script>f(true,-4)</script>"
    );
}

#[test]
fn references() {
    let numbers = [1, 2];
    let code = String::from("a();");
    let trusted = Trusted(&code);
    let mut last = 3;
    let last = &mut last;
    let cached = Arc::new(html! { b {} });
    assert_eq!(
        html! {
            script { @for number in &numbers { (number) "," } (&&trusted) (last) (cached) (Box::new(4)) }
        }
        .into_string(),
        "<script>1,2,a();3<b></b>4</script>"
    );
}

#[test]
fn trusted_code_is_unchanged() {
    let js = r#"for (;i<scriptless && "a" > b;) x.replace(/</g, '&lt;'); <!-- old"#;
    let css = ".menu > li:not(\"a\") { background: url(/a?b&c) }";
    assert_eq!(
        html! { script { (Trusted(js)) } style { (Trusted(css)) } }.into_string(),
        format!(
            "<script>{}</script><style>{css}</style>",
            js.replace("<script", r"<\u0073cript")
        )
    );
}

#[test]
fn trusted_code_cannot_end_the_element() {
    assert_eq!(
        html! { script { (Trusted("'</script></SCRIPT><Script></p></noscript>")) } }.into_string(),
        r"<script>'<\/script><\/SCRIPT><\u0053cript></p><\/noscript></script>"
    );
    assert_eq!(
        html! { style { (Trusted("'</style></Script><script>é</é'")) } }.into_string(),
        r"<style>'<\/style><\/Script><script>é</é'</style>"
    );
}

#[test]
fn trusted_takes_any_text() {
    let shared: Arc<str> = Arc::from("a&");
    assert_eq!(
        html! {
            script {
                (Trusted("b&"))
                (Trusted(String::from("c&")))
                (Trusted(&shared))
                (Trusted(std::borrow::Cow::Borrowed("d&")))
            }
        }
        .into_string(),
        "<script>b&c&a&d&</script>"
    );
}

#[test]
fn literals_are_verbatim() {
    const STATIC: Html = html! {
        style { ".a > .b { content: \"&\" }" }
        script { "a && b;" "x.replace(/</g, '')" }
    };
    assert_eq!(
        STATIC.into_string(),
        "<style>.a > .b { content: \"&\" }</style><script>a && b;x.replace(/</g, '')</script>"
    );
}

#[test]
fn control_flow() {
    let kind = Some(7);
    let result = html! {
        script {
            @if let Some(kind) = kind { "x = " (kind) " && 1;" }
            @match kind { Some(kind) => (kind), None => "none&" }
            @let next = 8;
            (next)
        }
        p { "&" }
    };
    assert_eq!(
        result.into_string(),
        "<script>x = 7 && 1;78</script><p>&amp;</p>"
    );
}

#[test]
fn nested_templates_are_html() {
    let text = "<\"&\">";
    let expected = "<script><p>&lt;&quot;&amp;&quot;&gt;</p></script>";
    let eager = html! { p { (text) } };
    let lazy = html_lazy! { p { (text) } };
    let maud = maud::html! { p { (text) } };
    assert_eq!(html! { script { (eager) } }.into_string(), expected);
    assert_eq!(html! { script { (lazy) } }.into_string(), expected);
    assert_eq!(html! { script { (maud) } }.into_string(), expected);
}

#[test]
fn nested_elements_are_html() {
    let text = "<\"&\">";
    let result = html! {
        script type="text/template" {
            p title=(text) lang="<&>" { (text) "<&>" }
            "a&"
            style { ".a > b" }
        }
        p { (text) }
    };
    assert_eq!(
        result.into_string(),
        concat!(
            r#"<script type="text/template">"#,
            r#"<p title="&lt;&quot;&amp;&quot;&gt;" lang="&lt;&amp;&gt;">"#,
            "&lt;&quot;&amp;&quot;&gt;&lt;&amp;&gt;</p>",
            "a&<style>.a > b</style></script>",
            "<p>&lt;&quot;&amp;&quot;&gt;</p>",
        )
    );
}

#[test]
fn foreign_content_decodes_entities() {
    let icon = html! { b {} };
    assert_eq!(
        html! {
            svg {
                style { ".a > b" (Trusted("</style>&")) (1) (icon) }
                foreignObject { style { ".a > b" } }
                script { (json("<&>")) }
            }
        }
        .into_string(),
        concat!(
            "<svg><style>.a &gt; b&lt;/style&gt;&amp;1<b></b></style>",
            "<foreignObject><style>.a > b</style></foreignObject>",
            r#"<script>"\u003c\u0026\u003e"</script></svg>"#
        )
    );
}

#[test]
fn names_are_case_insensitive() {
    assert_eq!(
        html! { STYLE { "a > b" } Script { (Trusted("a > b")) } }.into_string(),
        "<STYLE>a > b</STYLE><Script>a > b</Script>"
    );
}

#[test]
fn srcdoc_escapes_the_document_once_more() {
    assert_eq!(
        html! { iframe srcdoc=(html! { script { (json("&")) "&" } }) {} }.into_string(),
        concat!(
            r#"<iframe srcdoc="&lt;script&gt;&quot;\u0026&quot;&amp;"#,
            r#"&lt;/script&gt;"></iframe>"#
        )
    );
}

#[test]
fn textarea_and_title_decode_entities() {
    let text = "</title></textarea>&";
    assert_eq!(
        html! { title { (text) } textarea { (text) } }.into_string(),
        concat!(
            "<title>&lt;/title&gt;&lt;/textarea&gt;&amp;</title>",
            "<textarea>&lt;/title&gt;&lt;/textarea&gt;&amp;</textarea>"
        )
    );
}
