//! `js_stubs!`: the scan of a JS action file (`js::export_arity`), one case per rule and
//! per known blind spot, and stubs of the files in `js_actions/` called through `js!`.

#![cfg(feature = "datastar")]

use locksley::{Html, Signals, html, js::export_arity};

/// `(what, source, name, expected)`: the scan's rules.
const RULES: &[(&str, &str, &str, Option<usize>)] = &[
    (
        "the context and one argument",
        "export function menuLeft(_, x) {}\n",
        "menuLeft",
        Some(1),
    ),
    (
        "only the context",
        "export function anchorLeft({ el }) {}",
        "anchorLeft",
        Some(0),
    ),
    (
        "no parameter at all",
        "export function tick() {}",
        "tick",
        Some(0),
    ),
    (
        "indented, a tab between the words, a space before `(`",
        "  export\tfunction  focusId (_, id) {}",
        "focusId",
        Some(1),
    ),
    (
        "a destructured context and default values with calls and arrays",
        "export function f({ el, evt }, a = g(1, 2), [b, c] = [1, 2], { d } = {}) {}",
        "f",
        Some(3),
    ),
    (
        "parameters over several lines with a trailing comma",
        "export function f(\n  _,\n  a,\n  b,\n) {}",
        "f",
        Some(2),
    ),
    (
        "`\\r\\n` line endings",
        "const A = 1;\r\nexport function f(\r\n  _,\r\n  a,\r\n) {}\r\n",
        "f",
        Some(1),
    ),
    (
        "a byte order mark before the first line",
        "\u{feff}export function f(_, a) {}",
        "f",
        Some(1),
    ),
    (
        "the first match wins",
        "export function f(_, a) {}\nexport function f(_, a, b) {}",
        "f",
        Some(1),
    ),
    (
        "a longer name is another function",
        "export function menuLeftover(_, x) {}",
        "menuLeft",
        None,
    ),
    (
        "a shorter name is another function",
        "export function menu(_, x) {}",
        "menuLeft",
        None,
    ),
    (
        "not at the start of a line",
        "const x = 1; export function f(_, a) {}",
        "f",
        None,
    ),
    (
        "an export in a line comment",
        "// export function f(_, a) {}",
        "f",
        None,
    ),
    ("`async`", "export async function f(_, a) {}", "f", None),
    ("a generator", "export function* f(_, a) {}", "f", None),
    (
        "a generator with a space",
        "export function *f(_, a) {}",
        "f",
        None,
    ),
    (
        "an arrow function in a constant",
        "export const f = (_, a) => a;",
        "f",
        None,
    ),
    (
        "an export list",
        "function f(_, a) {}\nexport { f };",
        "f",
        None,
    ),
    ("no export", "function f(_, a) {}", "f", None),
    (
        "`export` and `function` joined",
        "exportfunction f(_) {}",
        "f",
        None,
    ),
    (
        "comments in the parameter list",
        "export function f(_, /* a, (b */ c, // d, e\n) {}",
        "f",
        Some(1),
    ),
    (
        "a comment after a trailing comma",
        "export function f(\n  _,\n  x, // the pointer's x\n  /* px */\n) {}",
        "f",
        Some(1),
    ),
    ("an empty file", "", "f", None),
    (
        "the name at the end of the file",
        "export function f",
        "f",
        None,
    ),
];

/// `(what, source, name, expected)`: what the scan does not understand. A change of the
/// scan shows up here.
const BLIND_SPOTS: &[(&str, &str, &str, Option<usize>)] = &[
    (
        "an export inside a block comment is found",
        "/*\nexport function f(_, a) {}\n*/",
        "f",
        Some(1),
    ),
    (
        "an export inside a template literal is found",
        "const s = `\nexport function f(_, a) {}\n`;",
        "f",
        Some(1),
    ),
    (
        "a comma in a string in a default value is counted",
        r#"export function f(_, sep = ",") {}"#,
        "f",
        Some(2),
    ),
    (
        "a bracket in a string in a default value is counted",
        r#"export function f(_, open = "(", a) {}"#,
        "f",
        Some(1),
    ),
    (
        "a rest parameter is one argument",
        "export function f(_, ...rest) {}",
        "f",
        Some(1),
    ),
    (
        "a default export is not found",
        "export default function f(_, a) {}",
        "f",
        None,
    ),
    (
        "a line break after `function` hides the export",
        "export function\nf(_, a) {}",
        "f",
        None,
    ),
    (
        "a line break before `(` hides the export",
        "export function f\n(_, a) {}",
        "f",
        None,
    ),
    (
        "a comment between the words hides the export",
        "export /* x */ function f(_, a) {}",
        "f",
        None,
    ),
    (
        "a comma in a regular expression is counted",
        "export function f(_, re = /,/g) {}",
        "f",
        Some(2),
    ),
    (
        "a lone `\\r` does not end a line",
        "const x = 1;\rexport function f(_, a) {}",
        "f",
        None,
    ),
    (
        "a no-break space after a trailing comma is a parameter",
        "export function f(_, a,\u{a0}) {}",
        "f",
        Some(2),
    ),
    (
        "a parameter list that is never closed ends with the file",
        "export function f(_, a",
        "f",
        Some(1),
    ),
];

#[test]
fn scan_rules() {
    for &(what, source, name, expected) in RULES.iter().chain(BLIND_SPOTS) {
        assert_eq!(export_arity(source, name), expected, "{what}");
    }
}

// The same scan in the compiler's `const` interpreter, as the generated checks run it.
const _: () = {
    assert!(matches!(
        export_arity("export function menuLeft(_, x) {}", "menuLeft"),
        Some(1)
    ));
    assert!(matches!(
        export_arity("export function f() {}", "f"),
        Some(0)
    ));
    assert!(matches!(
        export_arity("export function f(\r\n  _,\r\n  a,\r\n) {}\r\n", "f"),
        Some(1)
    ));
    assert!(matches!(
        export_arity(
            "\u{feff}export function f({ el }, [a, b] = [1, 2], c) {}",
            "f"
        ),
        Some(2)
    ));
    assert!(export_arity("export function menuLeftover(_, x) {}", "menuLeft").is_none());
    assert!(export_arity("export async function f(_, a) {}", "f").is_none());
    assert!(export_arity("// export function f(_, a) {}", "f").is_none());
};

/// The fixture files' text: the stubs below and the scan agree on them.
#[test]
fn scan_fixture_files() {
    let menu = include_str!("js_actions/menu.js");
    assert_eq!(export_arity(menu, "menuLeft"), Some(1));
    assert_eq!(export_arity(menu, "anchorLeft"), Some(0));
    let press = include_str!("js_actions/press.js");
    assert_eq!(export_arity(press, "pressStart"), Some(0));
    assert_eq!(export_arity(press, "pressReleased"), Some(0));
    let many = include_str!("js_actions/many.js");
    assert_eq!(export_arity(many, "eightArguments"), Some(8));
}

#[expect(dead_code, reason = "the test only needs the signal, not the struct")]
#[derive(Signals)]
struct RowSignals {
    menu_x: i64,
}

mod signal {
    pub(crate) use super::row_signals::*;
}

mod action {
    locksley::js_stubs! {
        "js_actions/menu.js":
        /// The left edge for `--menu-x`, kept in the viewport.
        fn menuLeft(x: Num) -> Str;
        fn anchorLeft() -> Num;
    }
    locksley::js_stubs! {
        "js_actions/press.js":
        fn pressStart();
        fn pressReleased() -> Stmts;
    }
    locksley::js_stubs! {
        "js_actions/many.js":
        fn eightArguments(
            a: Num, b: Num, c: Num, d: Num, e: Str, f: Str, g: Bool, h: Any,
        );
    }
}

/// A row calling every stub (`eightArguments` also checks that the stubs pass clippy
/// under `just lint`).
fn row() -> Html {
    html! {
        li data-on:pointerdown=js!{ @pressStart() }
            data-on:pointerup=js!{ @pressReleased() }
            data-on:click=js!{ $menu_x = @anchorLeft() }
            data-style:--menu-x=js!{ @menuLeft($menu_x) }
            data-init=js!{ @eightArguments(1, 2, 3, $menu_x, "e", "f", true, null) } { "Row" }
    }
}

#[test]
fn row_calls_the_actions() {
    assert_eq!(
        row().into_string(),
        concat!(
            r#"<li data-on:pointerdown="@pressStart()" data-on:pointerup="@pressReleased()""#,
            r#" data-on:click="$menu_x = @anchorLeft()" data-style:--menu-x="@menuLeft($menu_x)""#,
            r#" data-init="@eightArguments(1, 2, 3, $menu_x, &quot;e&quot;, &quot;f&quot;, true, null)">"#,
            "Row</li>",
        )
    );
}
