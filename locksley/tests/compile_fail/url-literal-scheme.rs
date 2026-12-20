// A literal URL on a URL attribute is scheme-checked at compile time.
use locksley::html;

fn main() {
    let _ = html! { a href="javascript:void(0)" {} };
    let _ = html! { a href="JaVaScRiPt:void(0)" {} };
    let _ = html! { a href=" javascript:x" {} };
    let _ = html! { a href="java\tscript:x" {} };
    let _ = html! { a href="java\nscript:x" {} };
    let _ = html! { a href="\u{1}javascript:x" {} };
    let _ = html! { a href="vbscript:x" {} };
    let _ = html! { a href="data:text/html,<p>" {} };
    let _ = html! { a href="DATA:text/html,<p>" {} };
    let _ = html! { a href="about:blank" {} };
    let _ = html! { iframe src="javascript:x" {} };
    let _ = html! { form action="javascript:x" {} };
    let _ = html! { button formaction="javascript:x" {} };
    let _ = html! { svg { a xlink:href="javascript:x" {} } };
    let _ = html! { a href={ "java" "script:x" } {} };
    let _ = html! { a href={ "java\tscript" ":x" } {} };
    let _ = html! { a href="java script:x" {} };
    let _ = html! { a HREF="javascript:x" {} };
}
