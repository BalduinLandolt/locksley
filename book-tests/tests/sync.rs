//! Keeps the book in sync with the code.
//!
//! - `book/src/SUMMARY.md` and the chapter list of `src/lib.rs` agree (`src/lib.rs` also
//!   includes the README).
//! - Every fenced block of the book and the README has a language tag, and no Rust line
//!   is hidden by accident.
//! - The rule tables of "Coming from Maud": every right form, and every wrong form that is
//!   not enforced, compiles in this file (the modules below); every enforced rule names
//!   its trybuild case under `locksley/tests/`, and its quotes are in the case's `.stderr`;
//!   a rule marked **lint** names the lint that reports its wrong form and not its right one.
//! - The list in "Lints" is what the registry of `locksley_syntax::lint` gives;
//!   `LOCKSLEY_BLESS=1` rewrites it.
//!
//! The modules are gated only with `#[cfg(not(feature = "strict-values"))]` (for the
//! wrong forms that the feature rejects); the sync test rejects any other `cfg`, so no
//! form is compiled out silently. When you edit a table row, edit the forms here too.

use std::{
    fmt::Write,
    fs,
    path::{Path, PathBuf},
};

use locksley_syntax::{
    check::CheckOptions,
    lint::{Input, REGISTRY, Scope, find, lint},
    parse_str,
};

/// The right forms of "Maud and HTML habits", "`script` and `style`", "Id references" and
/// "Quoted escape hatches", and the wrong forms of those tables that compile.
mod rules {
    use locksley::{Html, Id, Trusted, html, json};

    const CSS: &str = "a > b {}";

    mod id {
        locksley::ids! { new-title, books, books-title, books-hint, title-hint, legacy, book-(u32) }
    }

    mod class {
        pub(crate) const BOOK_LIST: &str = "book-list";
        pub(crate) const PANEL: &str = "panel";
        pub(crate) const LEAD: &str = "lead";
        pub(crate) const OPEN: &str = "open";
        pub(crate) const CLOSED: &str = "closed";
    }

    /// A typed route, as an app's `TypedPath` is.
    pub struct Page;

    impl std::fmt::Display for Page {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("/books")
        }
    }

    impl locksley::js::Route for Page {}

    pub fn right_forms(late: bool, open: bool, hint: &str, number: u32) -> Html {
        let row = format!("book-{number}");
        let page = Page;
        let row_id = Id::new(&row);
        let theme = "dark";
        let text = "Note";
        let id = number;
        let name = "Dune";
        html! {
            p #book-(id) {}
            div.book-list {}
            input #new-title;
            label for=#new-title { "Title" }
            p #legacy {}
            p.panel.lead {}
            p.lead title="Note" { "Note" }
            br;
            @if late { p { "Delayed" } }
            div.open[open].closed[!open] {}
            section aria-labelledby=(#books-title #books-hint) {
                h2 #books-title { "New" }
                p #books-hint { "This week" }
            }
            p #title-hint { "Short" }
            p aria-describedby=#title-hint {}
            label for=(row_id) {}
            p title=(hint) {}
            label for=(Id::new(&row)) {}
            div.panel {}
            p #books {}
            div."md:flex" {}
            p # "Legacy-Note" {}
            html "data-theme"=(theme) {}
            p "data-theme"=(theme) {}
            input value="x" required;
            p title=(text) {}
            p #(row_id) {}
            animate attributeName="href" values="/a;/b" {}
            a href="/books" {}
            a href=(page) {}
            iframe srcdoc=(html! { p { "Hi" } }) {}
            script { "let x = " (json(name)) ";" }
            style { (Trusted(CSS)) }
            script { r"let x = '<\/script>';" }
            script src="/app.js" {}
        }
    }

    pub fn wrong_forms(open: bool, id: u32) -> Html {
        let name = "Dune";
        let row_id = Id::new("row");
        html! {
            div.(class::BOOK_LIST) {}
            input #(id::NEW_TITLE);
            label for=(id::NEW_TITLE) {}
            p #(id::book__(id)) {}
            p aria-describedby=(#title-hint) {}
            label for=#(row_id) {}
            div.(if open { class::OPEN } else { class::CLOSED }) {}
            p #(Id::new("legacy")) {}
            div."panel" {}
            p # "books" {}
            button onclick="history.back()" {}
            iframe srcdoc="<p>Hi</p>" {}
            script { "let x = \"" (json(name)) "\";" }
        }
    }

    /// Wrong forms that `strict-values` turns into errors, so they compile only without it.
    #[cfg(not(feature = "strict-values"))]
    pub fn permissive_wrong_forms(id: u32, user_string: &str) -> Html {
        html! {
            p #(format!("book-{id}")) {}
            a href=(user_string) {}
        }
    }
}

/// The right forms of "Datastar names and values" and "`js!` values and signals" (and the
/// Datastar one of "Quoted escape hatches"), and the Datastar wrong forms that compile.
mod ds {
    use std::fmt;

    use locksley::{Html, Signals, html, js};

    mod class {
        pub(crate) const CARD: &str = "card";
    }

    /// The app's routes (a stand-in for an app's typed routes).
    #[derive(Clone, Copy)]
    pub enum Route {
        Save,
        CloseMenu,
        Search,
        KeepAlive,
        MoreBooks,
        Pick,
    }

    impl fmt::Display for Route {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(match self {
                Self::Save => "/save",
                Self::CloseMenu => "/menu/close",
                Self::Search => "/search",
                Self::KeepAlive => "/session/keep-alive",
                Self::MoreBooks => "/books/more",
                Self::Pick => "/pick",
            })
        }
    }

    impl locksley::js::Route for Route {}

    /// The page's client state.
    #[derive(Default, Signals)]
    pub(crate) struct PageSignals {
        /// The page's list; posted with every action, read only by the server.
        #[signals(server)]
        pub page: i64,
        pub title: String,
        pub open: bool,
        pub pop: String,
        pub count: i64,
        pub menu_x: i64,
    }

    /// What the answer that closes the menu sets (an SSE patch).
    #[derive(Signals)]
    #[signals(patch)]
    pub(crate) struct MenuClosed {
        pub pop: &'static str,
    }

    mod signal {
        pub(crate) use super::page_signals::*;
    }

    mod id {
        locksley::ids! { edit }
    }

    /// The app's JS functions: stubs written by hand in the shape `js_stubs!` expands
    /// to.
    #[expect(non_snake_case, reason = "the stubs keep the JS functions' names")]
    mod action {
        use locksley::js::{Arg, Call, Num, Stmts, Str};

        pub fn menuLeft(x: impl Arg<Num>) -> Call<Str> {
            Call::new("menuLeft", [x.into_arg()])
        }

        pub fn focusId(id: impl Arg<Str>) -> Call<Stmts> {
            Call::new("focusId", [id.into_arg()])
        }
    }

    pub fn right_forms(nonce: &str, name: &str, trigger: &str) -> Html {
        let save = js! { @post(Route::Save) };
        let close = js! { @post(Route::CloseMenu) };
        let search = js! { @get(Route::Search, signals = none) };
        let picked = js! { @post(Route::Pick) };
        let keep_alive = js! { @post(Route::KeepAlive) };
        let load_more = js! { @get(Route::MoreBooks, signals = none) };
        let token = "t";
        html! {
            p style="display: none" data-show=js!{ $open } {}
            p data-text=js!{ $title } {}
            html data-nonce=(nonce) {}
            button data-on:click=(save) {}
            div data-on:keydown=(close) {}
            div data-on:my-event__case.camel=(picked) {}
            input data-bind:new-title;
            input data-bind=$title;
            div data-ignore {}
            div.card data-ignore__self {}
            button data-on:click__throttle.1500ms=(save) {}
            input data-on:input__debounce.300ms=(search);
            div data-on-interval__duration.60s=(keep_alive) {}
            div data-on-intersect__once=(load_more) {}
            p data-show=js!{ $pop == "x" } {}
            p data-show=js!{ $count == 3 } {}
            div data-style:left=js!{ @menuLeft($menu_x) } {}
            button data-on:click=js!{ if $pop != "" { $pop = "" } } {}
            button data-on:click=js!{ @focusId(trigger) } {}
            button data-on:click=js!{ $title = name } {}
            p data-show=js!{ $pop != "" } {}
            p data-show=js!{ $open } {}
            input data-on:keydown=js!{ if evt.key == "Enter" { el.blur() } };
            div data-on-intersect=js!{ @get(Route::Search, signals = none) } {}
            button data-on:click=js!{ @post(Route::Save, form = #edit) } {}
            button data-on:click=js!{ @post(Route::Save, form) } {}
            button data-on:click=js!{ @post(Route::Save, headers = { "X-CSRF-Token": token }) } {}
        }
    }

    /// The Datastar wrong forms that compile.
    pub fn wrong_forms() -> Html {
        let save = js! { @post(Route::Save) };
        html! {
            button "data-on:click"=(save) {}
            p data-show=js!{ $open } {}
        }
    }
}

#[test]
fn forms_render() {
    let html = rules::right_forms(true, false, "Note", 7).into_string();
    assert!(html.contains(r#"<section aria-labelledby="books-title books-hint">"#));
    assert!(html.contains(r#"<div class="closed"></div>"#));
    assert!(html.contains(r#"<label for="book-7"></label><p title="Note"></p>"#));
    assert!(html.contains(
        r#"<a href="/books"></a><a href="/books"></a><iframe srcdoc="&lt;p&gt;Hi&lt;/p&gt;"></iframe>"#
    ));
    assert!(html.contains(r#"<div class="md:flex"></div><p id="Legacy-Note"></p>"#));
    assert!(html.contains(r#"<html data-theme="dark"></html>"#));
    assert!(html.contains(concat!(
        r#"<script>let x = "Dune";</script><style>a > b {}</style>"#,
        r"<script>let x = '<\/script>';</script>"
    )));
    let wrong = rules::wrong_forms(true, 7).into_string();
    assert!(wrong.contains(r#"<div class="open"></div><p id="legacy"></p>"#));

    let html = ds::right_forms("n0nce", "Dune", "row-more-7").into_string();
    assert!(html.contains(r#"<p style="display: none" data-show="$open"></p>"#));
    assert!(html.contains(concat!(
        r#"<div data-on-interval__duration.60s="@post(&quot;/session/keep-alive&quot;)">"#,
        "</div>",
    )));
    assert!(html.contains(r#"<div class="card" data-ignore__self></div>"#));
    assert!(html.contains(r#"<button data-on:click="$title = &quot;Dune&quot;"></button>"#));
    assert!(html.contains(r#"<button data-on:click="@focusId(&quot;row-more-7&quot;)"></button>"#));
    let wrong = ds::wrong_forms().into_string();
    assert_eq!(
        wrong,
        concat!(
            r#"<button data-on:click="@post(&quot;/save&quot;)"></button>"#,
            r#"<p data-show="$open"></p>"#
        )
    );
    assert_eq!(
        ds::PageSignals::default().to_string(),
        r#"{"page":0,"title":"","open":false,"pop":"","count":0,"menu_x":0}"#
    );
    assert_eq!(ds::MenuClosed { pop: "" }.to_string(), r#"{"pop":""}"#);
}

#[cfg(not(feature = "strict-values"))]
#[test]
fn permissive_wrong_forms_render() {
    assert_eq!(
        rules::permissive_wrong_forms(7, "javascript:x").into_string(),
        r#"<p id="book-7"></p><a href="about:invalid#locksley"></a>"#
    );
}

/// This file's own source, for the sync test.
const SOURCE: &str = include_str!("sync.rs");

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// The chapters in `SUMMARY.md` order, as paths under `book/src/`.
fn summary_chapters() -> Vec<String> {
    let summary = fs::read_to_string(root().join("book/src/SUMMARY.md")).unwrap();
    summary
        .lines()
        .filter_map(|line| {
            let start = line.find("](")? + 2;
            let end = start + line[start..].find(')')?;
            Some(line[start..end].to_owned())
        })
        .collect()
}

/// Every chapter as `(path under book/src, text)`.
fn chapters() -> Vec<(String, String)> {
    summary_chapters()
        .into_iter()
        .map(|path| {
            let text = fs::read_to_string(root().join("book/src").join(&path))
                .unwrap_or_else(|e| panic!("{path}: {e}"));
            (path, text)
        })
        .collect()
}

/// The chapters and the README (the crates.io page of `locksley`), all of them doctests.
fn doctest_sources() -> Vec<(String, String)> {
    let readme = fs::read_to_string(root().join("README.md")).unwrap();
    let mut sources = vec![("README.md".to_owned(), readme)];
    sources.extend(chapters());
    sources
}

/// A fenced block: its info string and its lines.
struct Block {
    info: String,
    lines: Vec<String>,
}

fn fenced_blocks(name: &str, text: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut current: Option<Block> = None;
    for line in text.lines() {
        if let Some(info) = line.trim().strip_prefix("```") {
            match current.take() {
                Some(block) => blocks.push(block),
                None => {
                    current = Some(Block {
                        info: info.to_owned(),
                        lines: Vec::new(),
                    });
                }
            }
        } else if let Some(block) = current.as_mut() {
            block.lines.push(line.to_owned());
        }
    }
    assert!(current.is_none(), "{name} has an unclosed code block");
    blocks
}

#[test]
fn summary_and_lib_agree() {
    let lib = fs::read_to_string(root().join("book-tests/src/lib.rs")).unwrap();
    let included: Vec<&str> = lib
        .match_indices("include_str!(\"../../")
        .map(|(start, needle)| {
            let rest = &lib[start + needle.len()..];
            &rest[..rest.find('"').unwrap()]
        })
        .collect();
    // The README first, then the chapters in SUMMARY.md order.
    let mut expected = vec!["README.md".to_owned()];
    expected.extend(
        summary_chapters()
            .iter()
            .map(|path| format!("book/src/{path}")),
    );
    assert_eq!(included, expected);
}

#[test]
fn blocks_are_tagged() {
    for (name, text) in doctest_sources() {
        for block in fenced_blocks(&name, &text) {
            assert!(
                [
                    "rust",
                    "rust,compile_fail",
                    "rust,no_run",
                    "rust,ignore",
                    "js",
                    "toml",
                    "text"
                ]
                .contains(&block.info.as_str()),
                "{name}: a ```{} block; use rust (with compile_fail, no_run or ignore), js, \
                 toml or text",
                block.info
            );
            if block.info.starts_with("rust") {
                for line in &block.lines {
                    // rustdoc and mdBook hide a line starting with `# `; a template line
                    // with a quoted id is written `## "x"`.
                    assert!(
                        !line.trim_start().starts_with("# \""),
                        "{name}: write a template line starting with `# \"` as `## \"`: {line}"
                    );
                }
            }
        }
    }
}

#[test]
fn book_has_no_em_dash() {
    for (name, text) in doctest_sources() {
        assert!(!text.contains('\u{2014}'), "{name} contains an em-dash");
    }
}

/// All whitespace runs collapsed to one space.
fn collapsed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The inline code spans of a Markdown cell.
fn code_spans(cell: &str) -> Vec<&str> {
    cell.split('`').skip(1).step_by(2).collect()
}

/// The `"..."` quotes of a Markdown cell, outside code spans.
fn quotes(cell: &str) -> Vec<String> {
    let mut quotes = Vec::new();
    let mut in_code = false;
    let mut current: Option<String> = None;
    for c in cell.chars() {
        match c {
            '`' => in_code = !in_code,
            '"' if !in_code => {
                match current.take() {
                    Some(quote) => quotes.push(quote),
                    None => current = Some(String::new()),
                }
                continue;
            }
            _ => {}
        }
        if let Some(quote) = current.as_mut() {
            quote.push(c);
        }
    }
    assert!(current.is_none(), "an unclosed quote in: {cell}");
    quotes
}

/// Whether `needle` occurs in `haystack` as whole template tokens: not glued to a
/// longer name (`p #books` does not match inside `p #books-hint`).
fn occurs_as_tokens(haystack: &str, needle: &str) -> bool {
    let boundary = |c: Option<char>| c.is_none_or(|c| c.is_whitespace() || "{}();".contains(c));
    haystack.match_indices(needle).any(|(start, _)| {
        boundary(haystack[..start].chars().next_back())
            && boundary(haystack[start + needle.len()..].chars().next())
    })
}

/// The trybuild cases named in a Markdown cell.
fn named_cases(cell: &str) -> Vec<&str> {
    code_spans(cell)
        .into_iter()
        .filter(|span| span.starts_with("compile_fail") && span.ends_with(".rs"))
        .collect()
}

/// The lints that report something in a form of a rule table, with the feature `datastar`.
fn lints_of(form: &str) -> Vec<&'static str> {
    let scope = Scope::of_function(&syn::parse_quote!(fn view(user_string: &str)));
    // Most forms leave out the element's body.
    for source in [form.to_owned(), format!("{form} {{}}")] {
        if let Ok(parsed) = parse_str(&source)
            && parsed.diagnostics.is_empty()
        {
            let options = CheckOptions { datastar: true };
            let findings = lint(&source, &parsed.template, &options, &scope);
            return findings.into_iter().map(|finding| finding.lint).collect();
        }
    }
    panic!("the form `{form}` does not parse");
}

fn trybuild_dir() -> PathBuf {
    root().join("locksley/tests")
}

#[test]
fn rule_tables_agree_with_the_code() {
    // The source without comment lines, collapsed: what compiles.
    let code = collapsed(
        &SOURCE
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n"),
    );
    // No form is compiled out by another `cfg`.
    for line in SOURCE.lines().map(str::trim) {
        if line.starts_with("#[cfg(") || line.starts_with("#![cfg(") {
            assert_eq!(
                line, r#"#[cfg(not(feature = "strict-values"))]"#,
                "unexpected cfg"
            );
        }
    }

    let chapter = fs::read_to_string(root().join("book/src/reference/coming-from-maud.md"))
        .expect("the chapter exists");
    let mut header = false;
    let mut rows = 0;
    for line in chapter.lines() {
        if line == "| Wrong | Right | Check |" {
            header = true;
            continue;
        }
        if !line.starts_with('|') {
            header = false;
            continue;
        }
        if !header || line.starts_with("|---") {
            continue;
        }
        let cells: Vec<&str> = line.split('|').collect();
        assert_eq!(cells.len(), 5, "a rule row has three cells: {line}");
        let (wrong, right, check) = (cells[1], cells[2], cells[3]);
        // Every right form compiles here.
        for form in code_spans(right) {
            assert!(
                occurs_as_tokens(&code, &collapsed(form)),
                "the right form `{form}` is not compiled in tests/sync.rs"
            );
        }
        if check.contains("**enforced**") {
            // Every enforced rule names its case, and its quotes are in the case's
            // diagnostics.
            let cases = named_cases(check);
            assert!(!cases.is_empty(), "an enforced rule names no case: {line}");
            let stderr: String = cases
                .iter()
                .map(|case| {
                    let path = trybuild_dir().join(case.replace(".rs", ".stderr"));
                    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
                })
                .collect();
            let quotes = quotes(check);
            assert!(
                !quotes.is_empty(),
                "an enforced rule quotes no error: {line}"
            );
            for quote in quotes {
                assert!(
                    stderr.contains(&quote),
                    "\"{quote}\" is not in the diagnostics of {cases:?}"
                );
            }
        } else {
            // The wrong form compiles; a check that starts rejecting it fails this test, so
            // the mark cannot go stale silently.
            for form in code_spans(wrong) {
                assert!(
                    occurs_as_tokens(&code, &collapsed(form)),
                    "the wrong form `{form}` is not compiled in tests/sync.rs"
                );
            }
            if check.contains("**lint**") {
                let name = code_spans(check).first().copied().unwrap_or_default();
                let lint = find(name).unwrap_or_else(|| panic!("no lint `{name}`: {line}"));
                let level = lint.default.as_str();
                let mark = format!("**lint** [`{name}`](lints.md#{name}), `{level}` by default");
                assert!(
                    check.trim_start().starts_with(&mark),
                    "the mark is not `{mark}`: {line}"
                );
                for form in code_spans(wrong) {
                    assert!(
                        lints_of(form).contains(&name),
                        "`{name}` does not report `{form}`"
                    );
                }
                for form in code_spans(right) {
                    let found = lints_of(form);
                    assert!(found.is_empty(), "{found:?} report the right form `{form}`");
                }
            } else {
                assert!(
                    check.trim_start().starts_with("convention"),
                    "no mark: {line}"
                );
                for form in code_spans(wrong) {
                    let found = lints_of(form);
                    assert!(
                        found.is_empty(),
                        "{found:?} report the convention's wrong form `{form}`: mark it **lint**"
                    );
                }
            }
        }
        rows += 1;
    }
    assert!(rows > 30, "the rule tables were not found ({rows} rows)");
}

#[test]
fn named_trybuild_cases_exist() {
    let tests = trybuild_dir();
    let mut named = 0;
    for (name, text) in chapters() {
        for prefix in ["compile_fail/", "compile_fail_datastar/"] {
            for (start, _) in text.match_indices(prefix) {
                let rest = &text[start..];
                let end = rest
                    .find(|c: char| !(c.is_ascii_alphanumeric() || "/_-.".contains(c)))
                    .unwrap_or(rest.len());
                let case = &rest[..end];
                if case == prefix {
                    continue;
                }
                assert!(case.ends_with(".rs"), "{name}: not a case file: {case}");
                assert!(tests.join(case).is_file(), "{name}: {case} does not exist");
                let stderr = tests.join(case.replace(".rs", ".stderr"));
                assert!(stderr.is_file(), "{} does not exist", stderr.display());
                named += 1;
            }
        }
    }
    assert!(named > 10, "the book names too few cases ({named})");
}

/// The registry as the list in the chapter "Lints".
fn lint_list() -> String {
    let mut list = String::new();
    for lint in REGISTRY {
        let form = |form: &str| match lint.example.input {
            Input::Ids => format!("ids! {{ {form} }}"),
            Input::Datastar | Input::Plain | Input::File => form.to_owned(),
        };
        write!(
            list,
            "### `{}`\n\n`{}` by default{}: {}.\n\n```text\n// wrong\n{}\n\n// right\n{}\n```\n\n",
            lint.name,
            lint.default.as_str(),
            if lint.fixable { ", fixable" } else { "" },
            lint.summary,
            form(lint.example.wrong),
            form(lint.example.right),
        )
        .expect("writing to a string");
    }
    list
}

#[test]
fn lint_reference_is_the_registry() {
    let path = root().join("book/src/reference/lints.md");
    let chapter = fs::read_to_string(&path).expect("the chapter exists");
    let begin = chapter.find("<!-- lints:begin").expect("the begin mark");
    let start = begin + chapter[begin..].find("-->\n").expect("its end") + "-->\n".len();
    let end = chapter.find("<!-- lints:end -->").expect("the end mark");
    let expected = format!("{}\n{}{}", &chapter[..start], lint_list(), &chapter[end..]);
    if std::env::var_os("LOCKSLEY_BLESS").is_some_and(|value| value == "1") {
        fs::write(&path, expected).expect("the chapter is writable");
        return;
    }
    assert!(
        chapter == expected,
        "the lints in book/src/reference/lints.md are not those of the registry \
         (syntax/src/lint/registry.rs).\nRun `LOCKSLEY_BLESS=1 cargo nextest run -p \
         locksley-book-tests lint_reference` and review the diff."
    );
}

#[test]
fn links_to_lints_name_a_lint() {
    let mut links = 0;
    for (chapter, text) in chapters() {
        for (start, prefix) in text.match_indices("lints.md#") {
            let name = text[start + prefix.len()..].split(')').next().unwrap();
            assert!(find(name).is_some(), "{chapter}: there is no lint `{name}`");
            links += 1;
        }
    }
    assert!(links > 15, "the book links too few lints ({links})");
}
