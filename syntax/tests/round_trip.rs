//! Lossless round trip: `print(parse_str(s)) == s`.
//!
//! The corpus (`tests/corpus/*.txt`) holds template bodies covering every construct,
//! comments in every position, odd spacing, and (in `recovery.txt`) invalid input that
//! recovers. Every file except `recovery.txt` must also parse without diagnostics.
//!
//! Every `html!` and `html_lazy!` body in the ported runtime tests (`locksley/tests/`,
//! compile-fail cases included) must round trip as well; bodies with `macro_rules!`
//! metavariables or errors do not have to parse cleanly.

#[path = "support/bodies.rs"]
mod bodies;

use bodies::{corpus, ported_test_bodies};
use locksley_syntax::{parse_str, print};

fn assert_round_trip(name: &str, source: &str) {
    let parsed = parse_str(source).unwrap_or_else(|error| panic!("{name}: lex error {error}"));
    let printed = print(&parsed.template);
    assert_eq!(
        printed, source,
        "{name}: printed template differs from source"
    );
}

#[test]
fn corpus_round_trips() {
    for (name, source) in corpus() {
        assert_round_trip(&name, &source);
    }
}

#[test]
fn valid_corpus_files_have_no_diagnostics() {
    for (name, source) in corpus() {
        let parsed = parse_str(&source).expect("corpus files lex");
        let messages: Vec<&str> = parsed
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.message.as_str())
            .collect();
        if name == "recovery.txt" {
            assert!(!messages.is_empty(), "{name}: expected diagnostics");
        } else {
            assert!(
                messages.is_empty(),
                "{name}: unexpected diagnostics {messages:?}"
            );
        }
    }
}

#[test]
fn edge_cases_round_trip() {
    for source in [
        "",
        " ",
        "// only a comment",
        "/* only a block comment */",
        "p",
        "@",
        "\n\n",
        "p{}",
        "p {}\n",
    ] {
        assert_round_trip(source, source);
    }
}

#[test]
fn ported_test_templates_round_trip() {
    for (name, body) in ported_test_bodies() {
        assert_round_trip(&name, &body);
    }
}

#[test]
fn lexing_errors_are_fatal() {
    for source in ["(", "p {", "}", "\"unterminated", "/* unterminated"] {
        assert!(parse_str(source).is_err(), "{source:?} should not lex");
    }
}

#[test]
fn id_families_round_trip() {
    for source in [
        // An element id.
        "div #task-(task) { }",
        "div #task - (task) { }",
        "div #user-(user)-access.card { }",
        "div #user - ( user ) - access { }",
        "div #row-(level.key())-(task) { }",
        "div #row-( level.key() )-(\n    task\n) { }",
        "div #a-() { }",
        // A single id reference and the items of a list.
        "label for=#row-link-(task) { }",
        "label for = # row-link - (task) { }",
        "p aria-describedby=(#hint #theme-desc-(key)) { }",
        "p aria-describedby=( # hint # theme - desc - (key) ) { }",
        // `js!`.
        "p data-on:click=js!{ @focusId(#user-(user)-access) } { }",
        "p data-attr:aria-controls=js!{ $open ? #row : #other } { }",
        "p data-on:click=js!{ @focusId( # user - (user) - access ) } { }",
        // Comments around the parts.
        "div /* a */ #task /* b */ - /* c */ (task /* d */) // e\n { }",
        // The other forms of an element id.
        "div #{ \"x\" (y) } { }",
        "div #(x) { }",
    ] {
        assert_round_trip(source, source);
    }
}

#[test]
fn id_families_parse_without_diagnostics() {
    for source in [
        "div #task-(task) { }",
        "div #user - ( user ) - access { }",
        "label for=#row-link-(task) { }",
        "p aria-describedby=(#hint #theme-desc-(key)) { }",
        "p data-on:click=js!{ @focusId(#user-(user)-access) } { }",
        "p data-attr:aria-controls=js!{ $open ? #row : #other } { }",
    ] {
        let parsed = parse_str(source).expect("lexes");
        assert!(
            parsed.diagnostics.is_empty(),
            "{source}: {:?}",
            parsed.diagnostics
        );
    }
}
