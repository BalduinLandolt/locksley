//! `js!` and `derive(Signals)`: the printed JavaScript for every grammar rule, the
//! parentheses of spliced values, JSON and `;` escaping, the `aria-*` rule and `html!`
//! integration.

#![cfg(feature = "datastar")]

use std::{borrow::Cow, fmt};

use axum_extra::routing::TypedPath;
use locksley::{
    Id, Signals, html, id, js,
    js::{Js, Route},
    json,
};
use serde::{Deserialize, Serialize};

mod id {
    locksley::ids! {
        notif-bell,
        main_nav,
        page-title,
        row-more-(i64),
        user-(i64)-access,
        row-(&'static str)-(i64),
    }
}

/// The page's signals.
#[derive(Serialize, Default, Signals)]
struct PageSignals {
    #[signals(server)]
    page_list: i64,
    pop: String,
    count: i64,
    open: bool,
    title: String,
    menu_from: String,
    menu_x: i64,
    new_title: String,
    new_deadline: String,
    new_assignee: i64,
    ratio: f64,
    _local: bool,
}

/// An answer that closes the popover and sets the title.
#[derive(Serialize, Signals)]
#[signals(patch)]
struct TitlePatch {
    pop: &'static str,
    title: String,
    count: i64,
}

mod signal {
    pub(crate) use super::page_signals::*;
}

/// Stubs of app JS functions, in the shape `js_stubs!` expands to.
#[expect(non_snake_case, reason = "the stubs keep the JS functions' names")]
mod action {
    use locksley::js::{Any, Arg, Bool, Call, Num, Stmts, Str};

    pub fn panelIsOpen() -> Call<Bool> {
        Call::new("panelIsOpen", [])
    }

    pub fn focusId(id: impl Arg<Str>) -> Call<Stmts> {
        Call::new("focusId", [id.into_arg()])
    }

    pub fn menuLeft(x: impl Arg<Num>) -> Call<Str> {
        Call::new("menuLeft", [x.into_arg()])
    }

    pub fn anchorLeft() -> Call<Any> {
        Call::new("anchorLeft", [])
    }

    pub fn shortDate(date: impl Arg<Str>, short: impl Arg<Any>) -> Call<Str> {
        Call::new("shortDate", [date.into_arg(), short.into_arg()])
    }
}

#[derive(TypedPath, Deserialize)]
#[typed_path("/tasks/{id}/status")]
struct TaskStatus {
    id: u32,
}

#[derive(TypedPath, Deserialize)]
#[typed_path("/notifications")]
struct NotificationsPanel;

/// A route without axum-extra: `Display` gives the path.
struct Plain(&'static str);

impl fmt::Display for Plain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl Route for Plain {}

const POP: &str = "notifications";
const POP_TASK_MENU: &str = "taskmenu";

fn text<K>(value: Js<K>) -> String {
    value.to_string()
}

#[test]
fn literals() {
    assert_eq!(text(js! { "x" }), r#""x""#);
    assert_eq!(text(js! { 12 }), "12");
    assert_eq!(text(js! { 1_000 }), "1000");
    assert_eq!(text(js! { 1.5 }), "1.5");
    assert_eq!(text(js! { true }), "true");
    assert_eq!(text(js! { false }), "false");
    assert_eq!(text(js! { null }), "null");
}

#[test]
fn strings_are_json_with_semicolons_escaped() {
    assert_eq!(
        text(js! { "Café; \"Menu\"\n\\" }),
        r#""Café\u003b \"Menu\"\n\\""#
    );
    // A literal and the same text from Rust render the same.
    let tricky = "a;b\"c\\d\u{1}\t</script>";
    assert_eq!(
        text(js! { "a;b\"c\\d\u{1}\t</script>" }),
        text(js! { tricky })
    );
    assert_eq!(text(js! { tricky }), r#""a\u003bb\"c\\d\u0001\t</script>""#);
}

#[test]
fn rust_values() {
    struct Person {
        id: (i64,),
    }
    let person = Person { id: (4,) };
    let name = String::from("Dune");
    let cow: Cow<'_, str> = Cow::Borrowed("c");
    let small: u32 = 7;
    let negative = -3_i32;
    assert_eq!(
        text(js! { $new_assignee == person.id.0 }),
        "$new_assignee === 4"
    );
    assert_eq!(text(js! { $title == name }), r#"$title === "Dune""#);
    assert_eq!(text(js! { $title == cow }), r#"$title === "c""#);
    assert_eq!(text(js! { $count == small }), "$count === 7");
    assert_eq!(text(js! { $count == negative }), "$count === -3");
    assert_eq!(text(js! { $ratio == 0.5 }), "$ratio === 0.5");
    assert_eq!(text(js! { $ratio == (2.0_f64) }), "$ratio === 2.0");
    assert_eq!(
        text(js! { $title == (format!("{}-{}", "a", 1)) }),
        r#"$title === "a-1""#
    );
    assert_eq!(
        text(js! { $title == name.to_uppercase() }),
        r#"$title === "DUNE""#
    );
    assert_eq!(
        text(js! { $title == id::NOTIF_BELL }),
        r#"$title === "notif-bell""#
    );
    assert_eq!(text(js! { $open == (1 < 2) }), "$open === true");
    // JSON has no text for these, JavaScript has.
    assert_eq!(text(js! { $ratio < f64::INFINITY }), "$ratio < Infinity");
    assert_eq!(text(js! { (f64::NEG_INFINITY) }), "-Infinity");
    assert_eq!(text(js! { (f64::NAN) }), "NaN");
    let signals = PageSignals {
        ratio: f64::INFINITY,
        ..PageSignals::default()
    };
    assert!(signals.to_string().contains(r#""ratio":null"#));
    // A negative number is parenthesised where a unary operator would bind it.
    assert_eq!(text(js! { (negative) }), "-3");
}

#[test]
fn signals() {
    assert_eq!(text(js! { $pop }), "$pop");
    assert_eq!(text(js! { $_local }), "$_local");
    let input = signal::title;
    assert_eq!(text(js! { $(input) == "x" }), r#"$title === "x""#);
    assert_eq!(signal::pop.name(), "pop");
    assert_eq!(signal::pop.to_string(), "pop");
}

#[test]
fn comparisons() {
    assert_eq!(text(js! { $pop == "x" }), r#"$pop === "x""#);
    assert_eq!(text(js! { $pop != "" }), r#"$pop !== """#);
    assert_eq!(text(js! { $count < 3 }), "$count < 3");
    assert_eq!(text(js! { $count > 3 }), "$count > 3");
    assert_eq!(text(js! { $count <= 3 }), "$count <= 3");
    assert_eq!(text(js! { $count >= 3 }), "$count >= 3");
    assert_eq!(text(js! { $pop == null }), "$pop === null");
}

#[test]
fn logic_and_precedence() {
    assert_eq!(
        text(js! { $count == 1 || $open && !$open }),
        "$count === 1 || $open && !$open"
    );
    assert_eq!(text(js! { !$open }), "!$open");
    assert_eq!(text(js! { !!$open }), "!!$open");
    assert_eq!(
        text(js! { $new_title.trim() == "" || $count == 0 }),
        r#"$new_title.trim() === "" || $count === 0"#
    );
}

#[test]
fn spliced_values_keep_their_precedence() {
    let either = js! { $open || $count > 1 };
    let both = js! { $open && $count > 1 };
    let compare = js! { $count == 2 };
    assert_eq!(
        text(js! { either && $open }),
        "($open || $count > 1) && $open"
    );
    assert_eq!(text(js! { both && $open }), "$open && $count > 1 && $open");
    assert_eq!(
        text(js! { $open && both }),
        "$open && ($open && $count > 1)"
    );
    assert_eq!(text(js! { !either }), "!($open || $count > 1)");
    assert_eq!(text(js! { !compare }), "!($count === 2)");
    assert_eq!(text(js! { compare == true }), "($count === 2) === true");
    assert_eq!(
        text(js! { either || both }),
        "$open || $count > 1 || $open && $count > 1"
    );
    let choice = js! { $open ? "a" : "b" };
    assert_eq!(
        text(js! { choice == "a" }),
        r#"($open ? "a" : "b") === "a""#
    );
    assert_eq!(
        text(js! { $title = choice }),
        r#"$title = $open ? "a" : "b""#
    );
    let negative = js! { (-2) };
    assert_eq!(text(js! { $count == negative }), "$count === -2");
}

#[test]
fn a_condition_built_in_a_loop() {
    // A spliced `js!` value keeps its precedence.
    let dates = ["2026-12-21", "2026-12-22"];
    let custom = dates.iter().fold(js! { $new_deadline != "" }, |all, date| {
        js! { all && $new_deadline != date.to_string() }
    });
    assert_eq!(
        text(custom),
        r#"$new_deadline !== "" && $new_deadline !== "2026-12-21" && $new_deadline !== "2026-12-22""#
    );
}

#[test]
fn ternaries_and_assignments() {
    let name = "x";
    assert_eq!(
        text(js! { $pop = $pop == name ? "" : name }),
        r#"$pop = $pop === "x" ? "" : "x""#
    );
    assert_eq!(text(js! { $open = !$open }), "$open = !$open");
    assert_eq!(text(js! { $count = 7 }), "$count = 7");
    assert_eq!(text(js! { $title = "a\"b;c" }), r#"$title = "a\"b\u003bc""#);
    assert_eq!(
        text(js! { $open ? $count == 1 ? "a" : "b" : "c" }),
        r#"$open ? $count === 1 ? "a" : "b" : "c""#
    );
}

#[test]
fn statements() {
    assert_eq!(
        text(js! { $pop = ""; $count = 1 }),
        r#"$pop = ""; $count = 1"#
    );
    assert_eq!(text(js! { $pop = ""; }), r#"$pop = """#);
    assert_eq!(
        text(js! {
            if $pop == POP { $pop = "" } else { @get(NotificationsPanel, signals = none) }
        }),
        r#"if ($pop === "notifications") { $pop = "" } else { @get("/notifications", {filterSignals: {include: /^$/}}) }"#
    );
    assert_eq!(
        text(
            js! { if $count == 1 { $pop = "a" } else if $count == 2 { $pop = "b" } else { $pop = "" } }
        ),
        r#"if ($count === 1) { $pop = "a" } else if ($count === 2) { $pop = "b" } else { $pop = "" }"#
    );
    assert_eq!(
        text(js! {
            if evt.key == "Escape" {
                if $pop == POP_TASK_MENU { @focusId($menu_from) }
                $pop = ""
            }
        }),
        r#"if (evt.key === "Escape") { if ($pop === "taskmenu") { @focusId($menu_from) }; $pop = "" }"#
    );
}

#[test]
fn spliced_statements_in_else() {
    // A single spliced `if` in the `else` branch prints as `else if`.
    let inner = js! { if $count == 2 { $pop = "b" } };
    assert_eq!(
        text(js! { if $count == 1 { $pop = "a" } else { inner } }),
        r#"if ($count === 1) { $pop = "a" } else if ($count === 2) { $pop = "b" }"#
    );
    // A spliced sequence that starts with an `if` keeps its braces.
    let several = js! { if $open { $pop = "" }; $count = 0 };
    assert_eq!(
        text(js! { if $count == 1 { $pop = "a" } else { several } }),
        r#"if ($count === 1) { $pop = "a" } else { if ($open) { $pop = "" }; $count = 0 }"#
    );
}

#[test]
fn rust_statements() {
    let create = js! { if $new_title.trim() != "" { @post(TaskStatus { id: 3 }) } };
    assert_eq!(
        text(js! { if evt.key == "Enter" { create } }),
        r#"if (evt.key === "Enter") { if ($new_title.trim() !== "") { @post("/tasks/3/status") } }"#
    );
    let close = js! { $pop = "" };
    assert_eq!(
        text(js! { close; @focusId(#notif-bell) }),
        r#"$pop = ""; @focusId("notif-bell")"#
    );
    let from_js = js! { @anchorLeft() };
    assert_eq!(text(js! { from_js; close }), r#"@anchorLeft(); $pop = """#);
}

#[test]
fn members() {
    assert_eq!(text(js! { evt.key == "Enter" }), r#"evt.key === "Enter""#);
    assert_eq!(
        text(js! { evt.pointerType != "mouse" }),
        r#"evt.pointerType !== "mouse""#
    );
    assert_eq!(text(js! { $menu_x = evt.clientX }), "$menu_x = evt.clientX");
    assert_eq!(text(js! { $menu_x = evt.clientY }), "$menu_x = evt.clientY");
    assert_eq!(
        text(js! { evt.ctrlKey || evt.metaKey || evt.shiftKey || evt.altKey }),
        "evt.ctrlKey || evt.metaKey || evt.shiftKey || evt.altKey"
    );
    assert_eq!(
        text(
            js! { if evt.key == "Enter" && !evt.repeat && !evt.isComposing { evt.preventDefault() } }
        ),
        r#"if (evt.key === "Enter" && !evt.repeat && !evt.isComposing) { evt.preventDefault() }"#
    );
    assert_eq!(
        text(js! { evt.preventDefault(); evt.stopPropagation() }),
        "evt.preventDefault(); evt.stopPropagation()"
    );
    assert_eq!(text(js! { el.focus() }), "el.focus()");
    assert_eq!(
        text(js! { el.blur(); el.remove() }),
        "el.blur(); el.remove()"
    );
    assert_eq!(
        text(js! { $new_title.trim() == "" }),
        r#"$new_title.trim() === """#
    );
    assert_eq!(
        text(js! { $pop.startsWith("detail") }),
        r#"$pop.startsWith("detail")"#
    );
    assert_eq!(
        text(js! { $pop.endsWith(POP) }),
        r#"$pop.endsWith("notifications")"#
    );
    assert_eq!(text(js! { $pop.includes("-") }), r#"$pop.includes("-")"#);
    assert_eq!(
        text(js! { $title.trim().length > 3 }),
        "$title.trim().length > 3"
    );
    let choice = js! { $open ? "a" : "b" };
    assert_eq!(
        text(js! { (choice).trim() }),
        r#"($open ? "a" : "b").trim()"#
    );
}

#[test]
fn ids() {
    assert_eq!(text(js! { #main_nav }), r#""main_nav""#);
    assert_eq!(text(js! { #notif-bell }), r#""notif-bell""#);
    assert_eq!(text(js! { # "free id" }), r#""free id""#);
    let computed = Id::new("row-7");
    assert_eq!(text(js! { #(computed) }), r#""row-7""#);
}

#[test]
fn id_families() {
    let task = 12;
    assert_eq!(text(js! { #row-more-(task) }), r#""row-more-12""#);
    assert_eq!(
        text(js! { @focusId(#user-(task)-access) }),
        r#"@focusId("user-12-access")"#
    );
    // A hole holds a Rust expression of its type, several of them too.
    let level = "priority";
    assert_eq!(
        text(js! { $menu_from == #row-(level)-(task + 1) }),
        r#"$menu_from === "row-priority-13""#
    );
    assert_eq!(
        text(js! { @focusId(#row-("x\"y")-(1)) }),
        r#"@focusId("row-x\"y-1")"#
    );
    // As a Rust value, an `Id` of a family is a string like any other.
    let trigger = id! {row - more - (task)};
    assert_eq!(
        text(js! { @focusId(trigger) }),
        r#"@focusId("row-more-12")"#
    );
    assert_eq!(text(js! { #(trigger) }), r#""row-more-12""#);
    assert_eq!(
        text(js! { $menu_from = trigger }),
        r#"$menu_from = "row-more-12""#
    );
}

#[test]
fn ids_in_conditionals() {
    let task = 12;
    assert_eq!(
        text(js! { $open ? #notif-bell : #page-title }),
        r#"$open ? "notif-bell" : "page-title""#
    );
    assert_eq!(
        text(js! { $open ? #row-more-(task) : # "a:b" }),
        r#"$open ? "row-more-12" : "a:b""#
    );
    assert_eq!(
        text(js! { $open ? # "a:b" : #notif-bell }),
        r#"$open ? "a:b" : "notif-bell""#
    );
    assert_eq!(
        html! { p data-attr:aria-controls=js!{ $open ? #notif-bell : #page-title } {} }
            .into_string(),
        r#"<p data-attr:aria-controls="$open ? &quot;notif-bell&quot; : &quot;page-title&quot;"></p>"#
    );
}

// `#(expr)` still takes strings, unless the feature `strict-values` is on.
#[cfg(not(feature = "strict-values"))]
#[test]
fn id_splices_take_strings() {
    let string = String::from("row-8");
    assert_eq!(
        text(js! { $menu_from = #(string) }),
        r#"$menu_from = "row-8""#
    );
    assert_eq!(text(js! { #(string) }), r#""row-8""#);
    assert_eq!(text(js! { #("a;b") }), r#""a\u003bb""#);
}

#[cfg(feature = "strict-values")]
#[test]
fn id_splices_take_only_ids_with_strict_values() {
    let owned = String::from("row-8");
    assert_eq!(text(js! { #(Id::new(&owned)) }), r#""row-8""#);
    assert_eq!(text(js! { #(Id::new("a;b")) }), r#""a\u003bb""#);
}

#[test]
fn id_families_in_attributes() {
    let task = 7;
    let result = html! {
        button #user-(task)-access data-on:click=js!{ @focusId(#row-more-(task)) }
            data-attr:aria-expanded=js!{ $menu_from == #user-(task)-access } { }
    };
    assert_eq!(
        result.into_string(),
        concat!(
            r#"<button id="user-7-access" data-on:click="@focusId(&quot;row-more-7&quot;)" "#,
            r#"data-attr:aria-expanded="String($menu_from === &quot;user-7-access&quot;)"></button>"#,
        )
    );
}

#[test]
fn backend_actions() {
    assert_eq!(
        text(js! { @post(TaskStatus { id: 12 }) }),
        r#"@post("/tasks/12/status")"#
    );
    assert_eq!(
        text(js! { @get(Plain("/x"), signals = none) }),
        r#"@get("/x", {filterSignals: {include: /^$/}})"#
    );
    assert_eq!(
        text(js! { @get(Plain("/x"), signals = all) }),
        r#"@get("/x")"#
    );
    assert_eq!(text(js! { @put(Plain("/x")) }), r#"@put("/x")"#);
    assert_eq!(
        text(js! { @patch(Plain("/x"), signals = all) }),
        r#"@patch("/x")"#
    );
    assert_eq!(
        text(js! { @get(Plain("/x"), signals = [$title]) }),
        r#"@get("/x", {filterSignals: {include: /^(title)(\.|$)/}})"#
    );
    assert_eq!(
        text(js! { @get(Plain("/x"), signals = []) }),
        r#"@get("/x", {filterSignals: {include: /^$/}})"#
    );
    let count = signal::count;
    assert_eq!(
        text(js! { @get(Plain("/x"), signals = [$title, $(count)], retry = never) }),
        r#"@get("/x", {filterSignals: {include: /^(title|count)(\.|$)/}, retry: "never"})"#
    );
    // Datastar's default `exclude` would drop a listed local signal.
    let local = locksley::js::Signal::<locksley::js::Bool>::new("_draft");
    assert_eq!(
        text(js! { @get(Plain("/x"), signals = [$title, $(local)]) }),
        r#"@get("/x", {filterSignals: {include: /^(title|_draft)(\.|$)/, exclude: /\._/}})"#
    );
    assert_eq!(
        text(js! { @query(Plain("/x"), payload = { q: $title }) }),
        r#"@query("/x", {payload: {"q": $title}})"#
    );
    assert_eq!(
        text(js! { @delete(Plain("/a;b"), signals = none) }),
        r#"@delete("/a\u003bb", {filterSignals: {include: /^$/}})"#
    );
    let route = TaskStatus { id: 5 };
    assert_eq!(text(js! { @post(route) }), r#"@post("/tasks/5/status")"#);
    // Borrowed, not moved.
    assert_eq!(route.id, 5);
}

#[test]
fn backend_action_options() {
    let r = Plain("/r");
    assert_eq!(
        text(js! { @post(r, form) }),
        r#"@post("/r", {contentType: "form"})"#
    );
    assert_eq!(
        text(js! { @get(r, form) }),
        r#"@get("/r", {contentType: "form"})"#
    );
    assert_eq!(
        text(js! { @post(r, retry = never) }),
        r#"@post("/r", {retry: "never"})"#
    );
    assert_eq!(
        text(js! { @put(r, signals = all, retry = never) }),
        r#"@put("/r", {retry: "never"})"#
    );
    assert_eq!(
        text(js! { @delete(r, signals = none, retry = never) }),
        r#"@delete("/r", {filterSignals: {include: /^$/}, retry: "never"})"#
    );
    // Datastar's default is not written.
    assert_eq!(text(js! { @post(r, retry = auto) }), r#"@post("/r")"#);
    assert_eq!(
        text(js! { @post(r, retry = error) }),
        r#"@post("/r", {retry: "error"})"#
    );
    assert_eq!(
        text(js! { @get(r, signals = all, retry = always) }),
        r#"@get("/r", {retry: "always"})"#
    );
    // One order in the output, whatever the order in the template.
    let expected = r#"@post("/r", {contentType: "form", retry: "never"})"#;
    assert_eq!(text(js! { @post(r, form, retry = never) }), expected);
    assert_eq!(text(js! { @post(r, retry = never, form) }), expected);
}

#[test]
fn backend_action_cancellation_and_hidden_tabs() {
    let r = Plain("/r");
    assert_eq!(
        text(js! { @get(r, signals = all, openWhenHidden = true) }),
        r#"@get("/r", {openWhenHidden: true})"#
    );
    assert_eq!(
        text(js! { @post(r, openWhenHidden = $open && !$_local) }),
        r#"@post("/r", {openWhenHidden: $open && !$_local})"#
    );
    // Datastar's default is not written.
    assert_eq!(
        text(js! { @post(r, requestCancellation = auto) }),
        r#"@post("/r")"#
    );
    assert_eq!(
        text(js! { @post(r, requestCancellation = cleanup) }),
        r#"@post("/r", {requestCancellation: "cleanup"})"#
    );
    assert_eq!(
        text(js! { @post(r, requestCancellation = disabled) }),
        r#"@post("/r", {requestCancellation: "disabled"})"#
    );
}

#[test]
fn backend_action_retry_tuning() {
    let r = Plain("/r");
    let wait: u32 = 10_000;
    assert_eq!(
        text(js! {
            @get(r, retryMaxCount = 1_000, retryMaxWait = wait, retryScaler = 1.5,
                retryInterval = $count, retry = always, requestCancellation = cleanup,
                openWhenHidden = true, signals = none)
        }),
        concat!(
            r#"@get("/r", {filterSignals: {include: /^$/}, openWhenHidden: true, "#,
            r#"requestCancellation: "cleanup", retry: "always", retryInterval: $count, "#,
            "retryScaler: 1.5, retryMaxWait: 10000, retryMaxCount: 1000})",
        )
    );
    assert_eq!(
        text(js! { @post(r, retryMaxCount = (1 + 2)) }),
        r#"@post("/r", {retryMaxCount: 3})"#
    );
    assert_eq!(
        text(js! { @post(r, retryMaxCount = $open ? 3 : f64::INFINITY) }),
        r#"@post("/r", {retryMaxCount: $open ? 3 : Infinity})"#
    );
}

#[test]
fn backend_action_payload() {
    let r = Plain("/r");
    let title = "a;b\"c";
    assert_eq!(
        text(js! {
            @post(r, payload = { title: $title, "a;b": title, draft: true, r#type: { n: 1, id: #notif-bell } })
        }),
        concat!(
            r#"@post("/r", {payload: {"title": $title, "a\u003bb": "a\u003bb\"c", "draft": true, "#,
            r#""type": {"n": 1, "id": "notif-bell"}}})"#,
        )
    );
    assert_eq!(
        text(js! { @get(r, payload = $title) }),
        r#"@get("/r", {payload: $title})"#
    );
    assert_eq!(
        text(js! { @post(r, payload = {}) }),
        r#"@post("/r", {payload: {}})"#
    );
    assert_eq!(
        text(js! { @post(r, payload = null) }),
        r#"@post("/r", {payload: null})"#
    );
}

/// `undefined` as the payload would send every signal.
#[test]
fn a_call_in_a_payload_is_never_undefined() {
    let r = Plain("/r");
    assert_eq!(
        text(js! { @get(r, payload = @anchorLeft()) }),
        r#"@get("/r", {payload: @anchorLeft() ?? null})"#
    );
    let either = js! { $open ? "x" : @anchorLeft() };
    assert_eq!(
        text(js! { @get(r, payload = { a: either }) }),
        r#"@get("/r", {payload: {"a": ($open ? "x" : @anchorLeft()) ?? null}})"#
    );
    assert_eq!(
        text(js! { @get(r, payload = $open && @anchorLeft()) }),
        r#"@get("/r", {payload: ($open && @anchorLeft()) ?? null})"#
    );
    assert_eq!(
        text(js! { @get(r, payload = { a: $open || evt.repeat }) }),
        r#"@get("/r", {payload: {"a": ($open || evt.repeat) ?? null}})"#
    );
    assert_eq!(
        text(js! { @get(r, payload = $count > 1) }),
        r#"@get("/r", {payload: $count > 1})"#
    );
}

#[test]
fn backend_action_payload_takes_json() {
    #[derive(serde::Serialize)]
    struct Filter {
        tags: Vec<&'static str>,
        page: usize,
    }
    let r = Plain("/r");
    let filter = Filter {
        tags: vec!["a;b", "</script>"],
        page: 2,
    };
    assert_eq!(
        text(js! { @post(r, payload = json(&filter)) }),
        r#"@post("/r", {payload: {"tags":["a\u003bb","\u003c\/script\u003e"],"page":2}})"#
    );
    assert_eq!(
        text(js! { @post(r, payload = $open ? json([1]) : json([2])) }),
        r#"@post("/r", {payload: ($open ? [1] : [2]) ?? null})"#
    );
    assert_eq!(
        text(js! { @post(r, payload = $open ? json([1]) : null) }),
        r#"@post("/r", {payload: ($open ? [1] : null) ?? null})"#
    );
    assert_eq!(
        text(js! { @post(r, payload = { q: $title, filter: (json(&filter.tags)) }) }),
        r#"@post("/r", {payload: {"q": $title, "filter": ["a\u003bb","\u003c\/script\u003e"]}})"#
    );
}

#[test]
fn backend_action_headers() {
    let r = Plain("/r");
    let token = String::from("t;1");
    assert_eq!(
        text(js! {
            @delete(r, retry = never, headers = { "X-CSRF-Token": token, "X-N": 1, Authorization: $title, "X-Open": $open })
        }),
        concat!(
            r#"@delete("/r", {headers: {"X-CSRF-Token": "t\u003b1", "X-N": 1, "#,
            r#""Authorization": $title, "X-Open": $open}, retry: "never"})"#,
        )
    );
    assert_eq!(
        text(js! { @post(r, headers = { "X-A": $open ? "a" : "b" }, form) }),
        r#"@post("/r", {contentType: "form", headers: {"X-A": $open ? "a" : "b"}})"#
    );
}

#[test]
fn backend_action_header_from_an_app_function() {
    let route = Plain("/tasks/3");
    let link = html! {
        a href=(route) data-on:click__prevent=js!{
            @get(route, signals = none, headers = { "side-panel-open": @panelIsOpen() })
        } { "Manage" }
    };
    assert_eq!(
        link.into_string(),
        concat!(
            r#"<a href="/tasks/3" data-on:click__prevent="@get(&quot;/tasks/3&quot;, "#,
            r#"{filterSignals: {include: /^$/}, "#,
            r#"headers: {&quot;side-panel-open&quot;: @panelIsOpen()}})">Manage</a>"#,
        )
    );
}

#[test]
fn backend_action_form_ids() {
    let r = Plain("/r");
    let selector = |id: &str| format!(r#"@post("/r", {{contentType: "form", selector: "{id}"}})"#);
    let task = 7;
    let id = Id::new("row-1");
    assert_eq!(
        text(js! { @post(r, form = #notif-bell) }),
        selector("#notif-bell")
    );
    assert_eq!(
        text(js! { @post(r, form = #row-more-(task)) }),
        selector("#row-more-7")
    );
    assert_eq!(text(js! { @post(r, form = #(id)) }), selector("#row-1"));
    // Escaped as CSS identifiers, then as JSON strings.
    assert_eq!(
        text(js! { @post(r, form = # "a.b:c") }),
        selector(r"#a\\2e b\\3a c")
    );
    assert_eq!(
        text(js! { @post(r, form = # "7a7") }),
        selector(r"#\\37 a7")
    );
    assert_eq!(text(js! { @post(r, form = # "-7") }), selector(r"#-\\37 "));
    assert_eq!(text(js! { @post(r, form = # "-") }), selector(r"#\\2d "));
    assert_eq!(text(js! { @post(r, form = # "é_1") }), selector("#é_1"));
}

#[test]
fn backend_action_options_in_an_attribute() {
    let result = html! {
        button data-on:click=js!{ @post(Plain("/r"), form = #notif-bell, retry = never) } { "Save" }
    };
    assert_eq!(
        result.into_string(),
        concat!(
            r#"<button data-on:click="@post(&quot;/r&quot;, {contentType: &quot;form&quot;, "#,
            r##"selector: &quot;#notif-bell&quot;, retry: &quot;never&quot;})">Save</button>"##,
        )
    );
}

#[test]
fn backend_actions_take_a_reference_to_a_route() {
    let plain = &Plain("/x");
    assert_eq!(text(js! { @get(plain, signals = all) }), r#"@get("/x")"#);
    assert_eq!(text(js! { @post(&plain) }), r#"@post("/x")"#);
    let status = &TaskStatus { id: 7 };
    assert_eq!(text(js! { @put(status) }), r#"@put("/tasks/7/status")"#);
    assert_eq!(
        text(js! { @patch(&status) }),
        r#"@patch("/tasks/7/status")"#
    );
    assert_eq!(text(js! { @delete(plain) }), r#"@delete("/x")"#);
}

#[test]
fn app_functions() {
    assert_eq!(text(js! { @menuLeft($menu_x) }), "@menuLeft($menu_x)");
    assert_eq!(
        text(js! { $menu_x = @anchorLeft() }),
        "$menu_x = @anchorLeft()"
    );
    assert_eq!(
        text(js! { @shortDate($new_deadline, true) }),
        "@shortDate($new_deadline, true)"
    );
    assert_eq!(
        text(js! { @focusId(#notif-bell) }),
        r#"@focusId("notif-bell")"#
    );
    let trigger = "row-more-12";
    assert_eq!(
        text(js! { @focusId(trigger) }),
        r#"@focusId("row-more-12")"#
    );
    let either = js! { $open ? "a" : "b" };
    assert_eq!(
        text(js! { @focusId(either) }),
        r#"@focusId($open ? "a" : "b")"#
    );
}

#[test]
fn debug_is_redacted() {
    assert_eq!(format!("{:?}", js! { "secret" }), "Js(..)");
    assert_eq!(format!("{:?}", signal::pop), r#"Signal("pop")"#);
}

#[test]
fn in_html() {
    let markup = html! {
        button
            data-on:click=js!{ $pop = $pop == POP ? "" : POP }
            data-attr:aria-expanded=js!{ $pop == POP }
            data-attr:aria-pressed=js!{ $open }
            data-attr:aria-invalid=js!{ $open ? "grammar" : "false" }
            data-attr:title=js!{ $open }
            data-show=js!{ $count > 0 && $title != "" }
            data-text=js!{ $title }
            data-style:--menu-x=js!{ @menuLeft($menu_x) }
            data-class:open=js!{ $open }
            data-computed:total=js!{ $count }
            data-signals:extra=js!{ 1 }
            data-init=js!{ $menu_x = @anchorLeft() }
            data-on-intersect=js!{ if $open { el.focus() } }
        { "Menu" }
        input data-bind=$title data-indicator=$open;
        p data-text=js!{ $count } {}
    }
    .into_string();
    assert_eq!(
        markup,
        concat!(
            r#"<button data-on:click="$pop = $pop === &quot;notifications&quot; ? &quot;&quot; : &quot;notifications&quot;""#,
            r#" data-attr:aria-expanded="String($pop === &quot;notifications&quot;)""#,
            r#" data-attr:aria-pressed="String($open)""#,
            r#" data-attr:aria-invalid="$open ? &quot;grammar&quot; : &quot;false&quot;""#,
            r#" data-attr:title="$open""#,
            r#" data-show="$count &gt; 0 &amp;&amp; $title !== &quot;&quot;""#,
            r#" data-text="$title""#,
            r#" data-style:--menu-x="@menuLeft($menu_x)""#,
            r#" data-class:open="$open""#,
            r#" data-computed:total="$count""#,
            r#" data-signals:extra="1""#,
            r#" data-init="$menu_x = @anchorLeft()""#,
            r#" data-on-intersect="if ($open) { el.focus() }">Menu</button>"#,
            r#"<input data-bind="title" data-indicator="open">"#,
            r#"<p data-text="$count"></p>"#,
        )
    );
}

#[test]
fn bound_properties() {
    let markup = html! {
        input data-bind__prop.value-as-number=$count;
        details data-bind:open__prop.open__event.toggle {}
        a data-bind:title__prop."href" {}
        a data-bind:title-2__prop."href" {}
        a data-bind__event.change__prop."href"=$title {}
        a data-bind__prop."href"=(signal::title) {}
        a "data-bind:title__prop.href" {}
    }
    .into_string();
    assert_eq!(
        markup,
        concat!(
            r#"<input data-bind__prop.value-as-number="count">"#,
            r#"<details data-bind:open__prop.open__event.toggle></details>"#,
            r#"<a data-bind:title__prop.href></a>"#,
            r#"<a data-bind:title-2__prop.href></a>"#,
            r#"<a data-bind__event.change__prop.href="title"></a>"#,
            r#"<a data-bind__prop.href="title"></a>"#,
            r#"<a data-bind:title__prop.href></a>"#,
        )
    );
}

#[test]
fn spliced_values_in_html() {
    let close = js! { $pop = "" };
    let open = js! { $open };
    let flag = js! { $open == true };
    let markup = html! {
        button data-on:click=(close) data-on:keydown=(&close) data-show=(open) data-attr:aria-pressed=(flag) data-bind=(signal::title) {}
    }
    .into_string();
    assert_eq!(
        markup,
        concat!(
            r#"<button data-on:click="$pop = &quot;&quot;" data-on:keydown="$pop = &quot;&quot;""#,
            r#" data-show="$open" data-attr:aria-pressed="String($open === true)" data-bind="title"></button>"#,
        )
    );
}

/// An app's own expression type: the object forms, which `js!` cannot write, take it
/// through `Display` (the attributes with a kind take only `js!` values).
struct Object(&'static str);

impl fmt::Display for Object {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl locksley::datastar::Expression for Object {}

#[test]
fn object_forms_take_an_app_expression() {
    let markup = html! {
        p data-attr=(Object("{x: $a}")) data-class=(&Object("{on: $a}"))
            data-style=(Object("{color: $c}")) {}
    }
    .into_string();
    assert_eq!(
        markup,
        r#"<p data-attr="{x: $a}" data-class="{on: $a}" data-style="{color: $c}"></p>"#,
    );
}

#[test]
fn signals_display_as_json() {
    let state = PageSignals {
        page_list: 3,
        pop: "x".to_owned(),
        title: r#"Café "for" <all>; $x @get(\"#.to_owned(),
        ratio: 1.0,
        ..PageSignals::default()
    };
    // The same text as `serde_json`, with `;` escaped.
    let json = serde_json::to_string(&state)
        .expect("serialises")
        .replace(';', "\\u003b");
    assert_eq!(state.to_string(), json);
    let markup = html! { div data-signals=(state) {} }.into_string();
    assert!(
        markup.starts_with(
            r#"<div data-signals="{&quot;page_list&quot;:3,&quot;pop&quot;:&quot;x&quot;"#
        ),
        "{markup}"
    );
    assert!(
        markup.contains(r#"&lt;all&gt;\u003b $x @get(\\&quot;"#),
        "{markup}"
    );

    let patch = TitlePatch {
        pop: "",
        title: "a;b".to_owned(),
        count: 2,
    };
    assert_eq!(
        patch.to_string(),
        r#"{"pop":"","title":"a\u003bb","count":2}"#
    );
    fn takes_signals(_: &impl locksley::datastar::Signals) {}
    takes_signals(&patch);
}

#[test]
fn signal_constants_have_the_field_kinds() {
    let _: js::Signal<js::Num> = signal::count;
    let _: js::Signal<js::Str> = signal::pop;
    let _: js::Signal<js::Bool> = signal::open;
    let _: js::Signal<js::Num> = signal::ratio;
    let _: js::Signal<js::Bool> = signal::_local;
    let _: js::Signal<js::Num> = signal::page_list;
}

#[test]
fn filters() {
    const USER: &str = r"^user\.";
    let count = signal::count;
    let name = String::from("a\"b;</pre>");
    assert_eq!(
        text(js! { include = [$title] }),
        r#"{"include": "^(title)(\\.|$)"}"#
    );
    assert_eq!(
        text(js! { exclude = [$title, $(count)], include = USER }),
        r#"{"include": "^user\\.", "exclude": "^(title|count)(\\.|$)"}"#
    );
    // Unlike for backend actions, Datastar has no default `exclude` here.
    let local = locksley::js::Signal::<locksley::js::Bool>::new("_draft");
    assert_eq!(
        text(js! { include = [$(local)] }),
        r#"{"include": "^(_draft)(\\.|$)"}"#
    );
    assert_eq!(text(js! { include = [] }), r#"{"include": "(?!)"}"#);
    assert_eq!(
        text(js! { include = (format!("^{name}")), exclude = "^é$" }),
        r#"{"include": "^a\"b\u003b</pre>", "exclude": "^é$"}"#
    );
    let path = "/tmp/";
    assert_eq!(
        text(js! { include = path, exclude = "/" }),
        r#"{"include": "(?:)/tmp/(?:)", "exclude": "(?:)/(?:)"}"#
    );
    assert_eq!(
        text(js! { include = r"^files\.src/", exclude = "/tmp$" }),
        r#"{"include": "^files\\.src/(?:)", "exclude": "(?:)/tmp$"}"#
    );
    assert_eq!(
        text(js! { include = ("/api/v"), exclude = "src/" }),
        r#"{"include": "(?:)/api/v", "exclude": "src/(?:)"}"#
    );
    let only = Some(js! { exclude = "x" });
    let built = js! { include = name.as_str() };
    let none: Option<Js<locksley::js::Filter>> = None;
    let markup = html! {
        pre data-json-signals__terse=js!{ include = [$title] } {}
        pre data-json-signals=[&only] {}
        pre data-json-signals=[none] {}
        p data-on-signal-patch=js!{ $count = 0 } data-on-signal-patch-filter=js!{ (built) } {}
    };
    assert_eq!(
        markup.into_string(),
        concat!(
            r#"<pre data-json-signals__terse="{&quot;include&quot;: &quot;^(title)(\\.|$)&quot;}"></pre>"#,
            r#"<pre data-json-signals="{&quot;exclude&quot;: &quot;x&quot;}"></pre>"#,
            r#"<pre></pre>"#,
            r#"<p data-on-signal-patch="$count = 0" data-on-signal-patch-filter="{&quot;include&quot;: "#,
            r#"&quot;a\&quot;b\u003b&lt;/pre&gt;&quot;}"></p>"#,
        )
    );
}
