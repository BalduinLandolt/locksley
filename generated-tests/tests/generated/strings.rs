//! Generated strings: what HTML, JSON, JavaScript, URL and Rust syntax treat specially.

use proptest::prelude::*;

/// Pieces a hostile value is made of. Halves of a token (`<!-`, `</`) meet the other half
/// in the next piece or in the template's own text.
const PIECES: &[&str] = &[
    "<",
    ">",
    "&",
    "\"",
    "'",
    "`",
    "=",
    "/",
    "\\",
    ";",
    "#",
    ":",
    "</",
    "/>",
    "<!--",
    "-->",
    "--!>",
    "<!-",
    "<!",
    "<?",
    "<![CDATA[",
    "]]>",
    "<b>",
    "</p>",
    "</div>",
    "</title>",
    "</textarea>",
    "</iframe>",
    "<script>",
    "</script>",
    "<script",
    "</SCRIPT ",
    "<!--<Script>",
    "</style>",
    "</noscript>",
    "*/",
    "<svg onload=x>",
    "<img src=x onerror=x>",
    " onclick=x ",
    "\" x=\"",
    "&amp;",
    "&lt;",
    "&quot;",
    "&#34;",
    "&#x3c;",
    "&#0;",
    "&lt",
    "&notit;",
    "\\\"",
    "\\u003c",
    "javascript:",
    "JaVaScRiPt:",
    "java\tscript:",
    "script:",
    "\u{1}javascript:",
    "data:text/html,",
    "https://example.org/",
    "HTTP:",
    "mailto:",
    "tel:",
    "//",
    "?a=1&b=2",
    "\0",
    "\u{1}",
    "\u{b}",
    "\u{c}",
    "\u{1b}",
    "\u{7f}",
    "\u{85}",
    "\t",
    "\n",
    "\r",
    "\r\n",
    " ",
    "\u{a0}",
    "\u{200b}",
    "\u{202e}",
    "\u{2028}",
    "\u{2029}",
    "\u{feff}",
    "\u{fffd}",
    "\u{ffff}",
    "\u{10ffff}",
    "é",
    "e\u{301}",
    "日本",
    "👩\u{200d}💻",
    "a",
    "0",
];

fn piece() -> impl Strategy<Value = String> {
    prop_oneof![
        6 => prop::sample::select(PIECES).prop_map(str::to_owned),
        1 => any::<char>().prop_map(String::from),
    ]
}

/// Any text, now and then thousands of characters long.
pub fn text() -> impl Strategy<Value = String> {
    let short = prop::collection::vec(piece(), 0..10).prop_map(|pieces| pieces.concat());
    let long = (prop::collection::vec(piece(), 1..10), 50_usize..200)
        .prop_map(|(pieces, times)| pieces.concat().repeat(times));
    prop_oneof![39 => short, 1 => long]
}

/// Text an [`Id`](locksley::Id) accepts: not empty, no ASCII whitespace.
pub fn id_text() -> impl Strategy<Value = String> {
    text().prop_map(|text| {
        let mut id: String = text.split(|c: char| c.is_ascii_whitespace()).collect();
        if id.is_empty() {
            id.push('x');
        }
        id
    })
}
