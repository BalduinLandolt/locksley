//! Parser unit tests: tree shape per construct, positions, recovery, Maud's soft
//! diagnostics and macro mode.

use locksley_syntax::{
    Diagnostic, Parsed,
    ast::{
        Attribute, AttributeType, ControlFlowKind, Element, ElementBody, ElementId,
        HtmlNameFragment, HtmlNameOrMarkup, IdFragment, IdRefItem, IdRefValue, IfOrBlock, Markup,
        NoElement,
    },
    js::{self, JsStmt},
    parse_maud, parse_str, parse_tokens, print,
};
use proc_macro2::{Delimiter, Group};
use quote::quote;
use syn::{Expr, Lit};

fn parse(source: &str) -> Parsed {
    parse_str(source).expect("test input lexes")
}

/// Parses a template that must have no diagnostics and returns its top-level markups.
fn parse_ok(source: &str) -> Vec<Markup<Element>> {
    let parsed = parse(source);
    assert!(
        parsed.diagnostics.is_empty(),
        "unexpected diagnostics for {source:?}: {:?}",
        messages(&parsed.diagnostics)
    );
    parsed.template.markups.markups
}

fn messages(diagnostics: &[Diagnostic]) -> Vec<String> {
    diagnostics.iter().map(|d| d.message.clone()).collect()
}

fn only<T>(mut items: Vec<T>) -> T {
    assert_eq!(items.len(), 1, "expected exactly one item");
    items.remove(0)
}

fn element(markup: Markup<Element>) -> Element {
    match markup {
        Markup::Element(element) => element,
        other => panic!("expected an element, got {other:?}"),
    }
}

fn line_column(diagnostic: &Diagnostic) -> (usize, usize) {
    let start = diagnostic.span.start();
    (start.line, start.column)
}

#[test]
fn element_with_body() {
    let element = element(only(parse_ok(r#"p { "hi" }"#)));
    assert_eq!(element.name.expect("named").to_string(), "p");
    assert!(element.attrs.is_empty());
    let ElementBody::Block(block) = element.body else {
        panic!("expected a block body");
    };
    let Markup::Lit(lit) = only(block.markups.markups) else {
        panic!("expected a literal");
    };
    assert_eq!(lit.value(), "hi");
}

#[test]
fn void_elements() {
    let element = element(only(parse_ok("br;")));
    assert!(matches!(element.body, ElementBody::Void(_)));
}

#[test]
fn implicit_div_and_name_punctuation() {
    let markups = parse_ok(".a {} svg:rect-x {}");
    let mut markups = markups.into_iter().map(element);
    let div = markups.next().expect("first element");
    assert!(div.name.is_none());
    let svg = markups.next().expect("second element");
    assert_eq!(svg.name.expect("named").to_string(), "svg:rect-x");
}

#[test]
fn a_hyphen_before_a_number_is_a_separator_in_names() {
    for name in ["-2", "-2px", "a--2", "a---2px", "a:-2", "a--2-b"] {
        let element = element(only(parse_ok(&format!(".{name} {{}}"))));
        let [
            Attribute::Class {
                name: HtmlNameOrMarkup::HtmlName(parsed),
                ..
            },
        ] = element.attrs.as_slice()
        else {
            panic!("{name}: expected one class");
        };
        assert_eq!(parsed.to_string(), name);
        for fragment in &parsed.name {
            assert!(!fragment.to_string().contains('-'), "{name}: {fragment}");
        }
    }
}

#[test]
fn raw_string_literal() {
    let Markup::Lit(lit) = only(parse_ok(r##"r#"a "b""#"##)) else {
        panic!("expected a literal");
    };
    assert_eq!(lit.value(), r#"a "b""#);
}

#[test]
fn splice() {
    let Markup::Splice { expr, .. } = only(parse_ok("(a + b)")) else {
        panic!("expected a splice");
    };
    assert!(matches!(expr.node, Expr::Binary(_)));
    assert_eq!(expr.text.as_deref(), Some("a + b"));
}

#[test]
fn semicolon_markup() {
    assert!(matches!(only(parse_ok(";")), Markup::Semi(_)));
}

#[test]
fn classes_and_ids() {
    let element = element(only(parse_ok(
        r#"p.a."b c".(dynamic).toggled[on] #main {}"#,
    )));
    let mut attrs = element.attrs.into_iter();

    let Some(Attribute::Class {
        name: HtmlNameOrMarkup::HtmlName(name),
        toggler: None,
        ..
    }) = attrs.next()
    else {
        panic!("expected class `a`");
    };
    assert!(matches!(
        name.name.first(),
        Some(HtmlNameFragment::Ident(_))
    ));

    let Some(Attribute::Class {
        name: HtmlNameOrMarkup::HtmlName(name),
        ..
    }) = attrs.next()
    else {
        panic!("expected quoted class");
    };
    assert!(matches!(
        name.name.first(),
        Some(HtmlNameFragment::LitStr(_))
    ));
    assert_eq!(name.to_string(), "b c");

    assert!(matches!(
        attrs.next(),
        Some(Attribute::Class {
            name: HtmlNameOrMarkup::Markup(Markup::Splice { .. }),
            ..
        })
    ));

    let Some(Attribute::Class {
        toggler: Some(toggler),
        ..
    }) = attrs.next()
    else {
        panic!("expected toggled class");
    };
    assert_eq!(toggler.cond.text.as_deref(), Some("on"));

    assert!(matches!(attrs.next(), Some(Attribute::Id { .. })));
    assert!(attrs.next().is_none());
}

#[test]
fn named_attributes() {
    let element = element(only(parse_ok(
        "input type=\"text\" checked disabled[off] value=[maybe] selected?[on] \
         data-a:b=(x) aria-label={ \"a\" (b) };",
    )));
    let attrs: Vec<(String, AttributeType, bool)> = element
        .attrs
        .into_iter()
        .map(|attr| match attr {
            Attribute::Named {
                name,
                question,
                attr_type,
            } => (name.to_string(), attr_type, question.is_some()),
            other => panic!("expected a named attribute, got {other:?}"),
        })
        .collect();
    let names: Vec<&str> = attrs.iter().map(|(name, ..)| name.as_str()).collect();
    assert_eq!(
        names,
        [
            "type",
            "checked",
            "disabled",
            "value",
            "selected",
            "data-a:b",
            "aria-label"
        ]
    );
    assert!(matches!(
        attrs[0].1,
        AttributeType::Normal {
            value: Markup::Lit(_),
            ..
        }
    ));
    assert!(matches!(attrs[1].1, AttributeType::Empty(None)));
    assert!(matches!(attrs[2].1, AttributeType::Empty(Some(_))));
    assert!(matches!(attrs[3].1, AttributeType::Optional { .. }));
    assert!(matches!(attrs[4].1, AttributeType::Empty(Some(_))));
    assert!(attrs[4].2, "the `?` is kept");
    assert!(matches!(
        attrs[5].1,
        AttributeType::Normal {
            value: Markup::Splice { .. },
            ..
        }
    ));
    let AttributeType::Normal {
        value: Markup::Block(block),
        ..
    } = &attrs[6].1
    else {
        panic!("expected a block value");
    };
    assert_eq!(block.markups.markups.len(), 2);
}

/// The attributes of the only element, as written (`.x`, `#x`, `name`).
fn attr_names(source: &str) -> Vec<String> {
    element(only(parse_ok(source)))
        .attrs
        .into_iter()
        .map(|attr| match attr {
            Attribute::Class { name, .. } => match name {
                HtmlNameOrMarkup::HtmlName(name) => format!(".{name}"),
                HtmlNameOrMarkup::Markup(_) => ".(..)".to_owned(),
            },
            Attribute::Id { id, .. } => match id {
                ElementId::Value(IdRefValue::Name(name)) => format!("#{name}"),
                ElementId::Value(IdRefValue::Splice { .. }) => "#(..)".to_owned(),
                ElementId::Markup(_) => "#{..}".to_owned(),
            },
            Attribute::Named { name, .. } => name.to_string(),
        })
        .collect()
}

#[test]
fn dots_continue_an_attribute_name_after_double_underscore() {
    assert_eq!(
        attr_names("input data-on:input__debounce.300ms.leading=(e);"),
        ["data-on:input__debounce.300ms.leading"]
    );
    assert_eq!(
        attr_names("div data-on-intersect__threshold.25__once.x=(e) {}"),
        ["data-on-intersect__threshold.25__once.x"]
    );
    assert_eq!(
        attr_names("div data-on:click__throttle.1s.noleading.trailing__prevent=(e) {}"),
        ["data-on:click__throttle.1s.noleading.trailing__prevent"]
    );
    // The punctuation is kept as `HtmlNamePunct::Dot`, the tags as fragments.
    let element = element(only(parse_ok("p data-x__a.b.1 {}")));
    let Attribute::Named { name, .. } = only(element.attrs) else {
        panic!("expected a named attribute");
    };
    let puncts: Vec<String> = name
        .name
        .pairs()
        .filter_map(|pair| pair.punct().map(ToString::to_string))
        .collect();
    assert_eq!(puncts, ["-", ".", "."]);
    assert!(matches!(
        name.name.last(),
        Some(HtmlNameFragment::LitInt(_))
    ));
}

#[test]
fn dots_after_names_without_double_underscore_or_colon_are_classes() {
    assert_eq!(
        attr_names("p data-show=(e) .x data-show .y title=(t) .z {}"),
        ["data-show", ".x", "data-show", ".y", "title", ".z"]
    );
    // Classes, element names and ids never continue with a dot.
    assert_eq!(attr_names("p.block__elem.x {}"), [".block__elem", ".x"]);
    assert_eq!(attr_names("p #a__b.x {}"), ["#a__b", ".x"]);
    let element = element(only(parse_ok("my__el.x {}")));
    assert_eq!(element.name.expect("named").to_string(), "my__el");
    assert_eq!(element.attrs.len(), 1);
}

#[test]
fn dots_continue_only_data_attribute_names() {
    // Outside `data-` names a `.` after `__` ends the name (the class after it is
    // misplaced, which the check reports).
    assert_eq!(attr_names("p foo__bar .x {}"), ["foo__bar", ".x"]);
    assert_eq!(attr_names("p foo__bar.x {}"), ["foo__bar", ".x"]);
    assert_eq!(attr_names("p aria-x__y.z {}"), ["aria-x__y", ".z"]);
    // `data-` names keep both triggers, in any case.
    assert_eq!(attr_names("p data-x__a.b.1 {}"), ["data-x__a.b.1"]);
    assert_eq!(attr_names("p DATA-x__a.b {}"), ["DATA-x__a.b"]);
    assert_eq!(
        attr_names("p DATA-bind:form.title {}"),
        ["DATA-bind:form.title"]
    );
    // Without a `:` or `__` yet, a `data-` name ends at the `.` too.
    assert_eq!(attr_names("div data-show .card {}"), ["data-show", ".card"]);
    // A float after a `.` in a name that does not continue is the class parse error.
    let parsed = parse("p foo__bar.1.5 {}");
    assert!(!parsed.diagnostics.is_empty());
    assert!(
        !messages(&parsed.diagnostics)[0].contains("modifier tag"),
        "{:?}",
        messages(&parsed.diagnostics)
    );
}

#[test]
fn dots_continue_an_attribute_name_after_a_colon() {
    // Signal paths in keys (`Cn` splits only at `__`).
    assert_eq!(
        attr_names("input data-bind:form.title data-signals:form.user.name=(e);"),
        ["data-bind:form.title", "data-signals:form.user.name"]
    );
    // A class after a keyed attribute without a value is part of the key.
    assert_eq!(
        attr_names("div data-indicator:busy .card {}"),
        ["data-indicator:busy.card"]
    );
    assert_eq!(
        attr_names("div.card data-indicator:busy {}"),
        [".card", "data-indicator:busy"]
    );
    // Only after a bare `data-`: other names with `:` end at `.` .
    assert_eq!(attr_names("div xml:lang .x {}"), ["xml:lang", ".x"]);
    assert_eq!(attr_names("div \"data\"-on:k .x {}"), ["data-on:k", ".x"]);
    // Element names are unaffected.
    let element = element(only(parse_ok("svg:rect.x {}")));
    assert_eq!(element.name.expect("named").to_string(), "svg:rect");
    assert_eq!(element.attrs.len(), 1);
}

#[test]
fn a_float_tag_is_an_error_with_the_fix() {
    // `1.5s` lexes as one float literal.
    let parsed = parse("div data-on:click__throttle.1.5s=(e) {} p {}");
    assert_eq!(
        messages(&parsed.diagnostics),
        [
            "`1.5s` cannot be a modifier tag: times are whole numbers with an optional `ms` \
          or `s` suffix"
        ]
    );
    assert_eq!(parsed.diagnostics[0].help, ["write `1500ms`"]);
    // Recovery: the next element still parses.
    assert!(matches!(
        parsed.template.markups.markups.last(),
        Some(Markup::Element(_))
    ));
    let parsed = parse("div data-on-interval__duration.0.25ms=(e) {}");
    assert_eq!(
        parsed.diagnostics[0].help,
        ["write a whole number of milliseconds"]
    );
    let parsed = parse("div data-on-interval__duration.0.0001s=(e) {}");
    assert_eq!(
        parsed.diagnostics[0].help,
        ["write the time in milliseconds, such as `1500ms`"]
    );
    // Milliseconds are whole numbers: no rounded suggestion for `1.5ms`.
    let parsed = parse("div data-on:click__debounce.1.5ms=(e) {}");
    assert_eq!(
        messages(&parsed.diagnostics),
        ["`1.5ms` cannot be a modifier tag: milliseconds are whole numbers"]
    );
    assert_eq!(
        parsed.diagnostics[0].help,
        ["write a whole number of milliseconds"]
    );
    // Not a time suffix: neutral wording.
    for (source, text) in [
        ("div data-on-intersect__threshold.0.5=(e) {}", "0.5"),
        ("div data-on:click__debounce.1e3=(e) {}", "1e3"),
    ] {
        let parsed = parse(source);
        assert_eq!(
            messages(&parsed.diagnostics),
            [format!(
                "`{text}` cannot be a modifier tag: modifier tags are names or whole numbers"
            )],
            "{source}"
        );
    }
    // Without `__` a float after `.` is the class parse error.
    let parsed = parse("div data-x .1.5 {}");
    assert!(
        !messages(&parsed.diagnostics)[0].contains("modifier tag"),
        "{:?}",
        messages(&parsed.diagnostics)
    );
}

#[test]
fn a_class_after_an_attribute_with_modifiers_is_a_tag() {
    assert_eq!(
        attr_names("div data-ignore__self .card {}"),
        ["data-ignore__self.card"]
    );
    // Before the attribute it stays a class; a value ends the name too.
    assert_eq!(
        attr_names("div.card data-ignore__self {}"),
        [".card", "data-ignore__self"]
    );
    assert_eq!(
        attr_names("div data-on:click__once=(e) .card {}"),
        ["data-on:click__once", ".card"]
    );
}

/// In Maud a `.` always ends the name.
#[test]
fn parse_maud_reads_a_class_after_a_data_name() {
    for (source, expected) in [
        (
            "p data-indicator:busy .card {}",
            [
                ("data-indicator:busy.card", ""),
                ("data-indicator:busy", ".card"),
            ],
        ),
        (
            r#"p data-a__b ."card" {}"#,
            [("data-a__b.card", ""), ("data-a__b", ".card")],
        ),
        (
            "p data-on:input__debounce.a {}",
            [
                ("data-on:input__debounce.a", ""),
                ("data-on:input__debounce", ".a"),
            ],
        ),
    ] {
        for (parse, (name, class)) in [parse_str, parse_maud].into_iter().zip(expected) {
            let parsed = parse(source).expect("lexes");
            assert_eq!(print(&parsed.template), source);
            let Some(Markup::Element(element)) = parsed.template.markups.markups.first() else {
                panic!("no element in {source:?}");
            };
            let mut names = element.attrs.iter().map(|attr| match attr {
                Attribute::Named { name, .. } => name.to_string(),
                Attribute::Class {
                    name: HtmlNameOrMarkup::HtmlName(name),
                    ..
                } => {
                    format!(".{name}")
                }
                _ => panic!("another attribute in {source:?}"),
            });
            assert_eq!(names.next().as_deref(), Some(name), "{source}");
            assert_eq!(names.next().unwrap_or_default(), class, "{source}");
        }
    }
    // In Maud `.300ms` is a class too, and a class takes no value.
    let source = "p data-on:input__debounce.300ms=(e) {}";
    assert!(parse_str(source).expect("lexes").diagnostics.is_empty());
    assert!(!parse_maud(source).expect("lexes").diagnostics.is_empty());
    // The next parse reads names as Locksley does.
    assert!(parse_str(source).expect("lexes").diagnostics.is_empty());
}

/// The attribute type of the only named attribute of the only element.
fn only_attr_type(source: &str) -> (String, AttributeType) {
    let element = element(only(parse_ok(source)));
    match only(element.attrs) {
        Attribute::Named {
            name, attr_type, ..
        } => (name.to_string(), attr_type),
        other => panic!("expected a named attribute, got {other:?}"),
    }
}

/// An id-reference item as written (`#name`, `#"q"` or `#(expr)`).
fn item_text(item: &IdRefItem) -> String {
    match &item.value {
        IdRefValue::Name(name) => match name.name.first() {
            Some(IdFragment::Name(HtmlNameFragment::LitStr(_))) => {
                format!("#{:?}", name.to_string())
            }
            _ => format!("#{name}"),
        },
        IdRefValue::Splice { expr, .. } => {
            format!("#({})", expr.text.as_deref().expect("tools mode"))
        }
    }
}

/// The item of a single id-reference value (`attr=#x`).
fn single(attr_type: &AttributeType) -> String {
    let AttributeType::IdRef { item, .. } = attr_type else {
        panic!("expected a single id reference, got {attr_type:?}");
    };
    item_text(item)
}

/// The items of a list of ids (`attr=(#a #b)`).
fn items(attr_type: &AttributeType) -> Vec<String> {
    let AttributeType::IdRefList { items, .. } = attr_type else {
        panic!("expected a list of ids, got {attr_type:?}");
    };
    assert!(!items.is_empty());
    items.iter().map(item_text).collect()
}

/// The element id of an `Attribute::Id`, as written.
fn element_id(attr: &Attribute) -> String {
    match attr {
        Attribute::Id {
            id: ElementId::Value(IdRefValue::Name(name)),
            ..
        } => match name.name.first() {
            Some(IdFragment::Name(HtmlNameFragment::LitStr(_))) => {
                format!("#{:?}", name.to_string())
            }
            _ => format!("#{name}"),
        },
        Attribute::Id {
            id: ElementId::Value(IdRefValue::Splice { expr, .. }),
            ..
        } => format!("#({})", expr.text.as_deref().expect("tools mode")),
        other => panic!("expected an element id, got {other:?}"),
    }
}

#[test]
fn id_reference_values() {
    let (name, attr_type) = only_attr_type("label for=#new-title {}");
    assert_eq!(name, "for");
    assert_eq!(single(&attr_type), "#new-title");

    let (_, attr_type) = only_attr_type(r#"label for=# "quoted id" {}"#);
    assert_eq!(single(&attr_type), r##"#"quoted id""##);

    // The parser knows syntax, not attribute semantics: any attribute parses.
    let (name, attr_type) = only_attr_type("p title=#x {}");
    assert_eq!(name, "title");
    assert_eq!(single(&attr_type), "#x");

    // A single spliced item parses (the check reports it).
    let (_, attr_type) = only_attr_type("label for=#(x) {}");
    assert_eq!(single(&attr_type), "#(x)");
}

#[test]
fn single_id_reference_is_followed_by_the_element_id() {
    // `attr=#a` is exactly one id; a following `#b` parses as the element's id (the
    // check reports it as misplaced).
    for (source, id) in [
        ("p aria-labelledby=#a #b {}", "#b"),
        (r#"p aria-labelledby=#a # "b" {}"#, r##"#"b""##),
        ("p aria-labelledby=#a #(x) {}", "#(x)"),
        ("label for=#a #b {}", "#b"),
    ] {
        let el = element(only(parse_ok(source)));
        let [Attribute::Named { attr_type, .. }, id_attr] = el.attrs.as_slice() else {
            panic!("expected the attribute and an id: {:?}", el.attrs);
        };
        assert_eq!(single(attr_type), "#a", "{source}");
        assert_eq!(element_id(id_attr), id, "{source}");
    }

    // `#{..}` too.
    let el = element(only(parse_ok(r#"p aria-labelledby=#a #{ "x" (y) } {}"#)));
    assert!(matches!(
        el.attrs.as_slice(),
        [
            Attribute::Named { .. },
            Attribute::Id {
                id: ElementId::Markup(Markup::Block(_)),
                ..
            }
        ]
    ));
}

#[test]
fn id_reference_lists() {
    let (_, attr_type) = only_attr_type("p aria-labelledby=(#title #subtitle) {}");
    assert_eq!(items(&attr_type), ["#title", "#subtitle"]);

    let (_, attr_type) =
        only_attr_type(r#"p aria-describedby=(#hint #(row_error) # "legacy-note") {}"#);
    assert_eq!(
        items(&attr_type),
        ["#hint", "#(row_error)", r##"#"legacy-note""##]
    );

    // A leading splice, odd whitespace.
    let (_, attr_type) = only_attr_type("p aria-labelledby=( #(extra)\n  #title );");
    assert_eq!(items(&attr_type), ["#(extra)", "#title"]);

    // A list on any attribute, and a list of one, parse (the check reports them).
    let (_, attr_type) = only_attr_type("label for=(#a #b) {}");
    assert_eq!(items(&attr_type), ["#a", "#b"]);
    let (_, attr_type) = only_attr_type("p aria-labelledby=(#a) {}");
    assert_eq!(items(&attr_type), ["#a"]);
    let (_, attr_type) = only_attr_type("p title=(#a #(x)) {}");
    assert_eq!(items(&attr_type), ["#a", "#(x)"]);
}

#[test]
fn other_parenthesised_values_stay_splices() {
    let (_, attr_type) = only_attr_type("p aria-labelledby=(x) {}");
    assert!(
        matches!(
            attr_type,
            AttributeType::Normal {
                value: Markup::Splice { .. },
                ..
            }
        ),
        "{attr_type:?}"
    );

    // `()` does not start with `#`: it is read as a splice, and an empty splice is a
    // parse error, as in Maud.
    let parsed = parse("p aria-labelledby=() {} br;");
    assert_eq!(
        messages(&parsed.diagnostics),
        ["unexpected end of input, expected an expression"]
    );
}

#[test]
fn id_reference_list_items_must_be_ids() {
    let expected = "expected an id in a list of ids: `#name`, `# \"name\"` or `#(expr)`";
    for (source, offending) in [
        ("p aria-labelledby=(#a b) {}", "b"),
        ("p aria-labelledby=(#a, #b) {}", ","),
        ("p aria-labelledby=(#a #{x}) {}", "{x}"),
        ("p aria-labelledby=(#a #@if c { }) {}", "@"),
        ("p aria-labelledby=(#[attr] x) {}", "[attr]"),
        ("p aria-labelledby=(#a #) {}", ")"),
    ] {
        let source = format!("{source} br;");
        let parsed = parse(&source);
        assert_eq!(print(&parsed.template), source);
        let diagnostics = unique_diagnostics(&parsed);
        let [(message, range)] = diagnostics.as_slice() else {
            panic!("expected one diagnostic for {source:?}: {diagnostics:?}");
        };
        assert_eq!(message, expected, "{source}");
        assert_eq!(&source[range.clone()], offending, "{source}");
        // Recovery skips the element and continues after it.
        let markups = &parsed.template.markups.markups;
        assert!(
            matches!(markups.as_slice(), [Markup::Error(_), Markup::Element(_)]),
            "{source}: {markups:?}"
        );
    }
}

#[test]
fn id_reference_list_in_macro_mode() {
    let tokens: proc_macro2::TokenStream =
        r#"p headers=(#a #(b) # "c") {}"#.parse().expect("lexes");
    let parsed = parse_tokens(tokens);
    assert!(parsed.diagnostics.is_empty());
    assert_eq!(
        print(&parsed.template),
        r#"p headers = ( # a # ( b ) # "c" ) { }"#
    );
}

#[test]
fn id_reference_in_macro_mode() {
    let tokens: proc_macro2::TokenStream = "label for=#new-title {}".parse().expect("lexes");
    let parsed = parse_tokens(tokens);
    assert!(parsed.diagnostics.is_empty());
    assert_eq!(print(&parsed.template), "label for = # new - title { }");
}

#[test]
fn raw_identifiers_in_names() {
    let element = element(only(parse_ok(r#"r#type r#for="x" {}"#)));
    assert_eq!(element.name.expect("named").to_string(), "r#type");
}

#[test]
fn if_else_chain() {
    let Markup::ControlFlow(control_flow) =
        only(parse_ok("@if a { } @else if let Some(b) = c { } @else { }"))
    else {
        panic!("expected control flow");
    };
    let ControlFlowKind::If(if_expr) = control_flow.kind else {
        panic!("expected @if");
    };
    assert_eq!(if_expr.cond.text.as_deref(), Some("a"));
    let (_, _, branch) = if_expr.else_branch.expect("else branch");
    let IfOrBlock::If(else_if) = *branch else {
        panic!("expected @else if");
    };
    assert!(matches!(else_if.cond.node, Expr::Let(_)));
    let (_, _, branch) = else_if.else_branch.expect("final else");
    assert!(matches!(*branch, IfOrBlock::Block(_)));
}

#[test]
fn for_and_while() {
    let markups = parse_ok("@for (i, x) in xs.iter().enumerate() { } @while i < 3 { }");
    let mut kinds = markups.into_iter().map(|markup| match markup {
        Markup::ControlFlow(control_flow) => control_flow.kind,
        other => panic!("expected control flow, got {other:?}"),
    });
    let Some(ControlFlowKind::For(for_expr)) = kinds.next() else {
        panic!("expected @for");
    };
    assert_eq!(for_expr.pat.text.as_deref(), Some("(i, x)"));
    assert_eq!(for_expr.expr.text.as_deref(), Some("xs.iter().enumerate()"));
    let Some(ControlFlowKind::While(while_expr)) = kinds.next() else {
        panic!("expected @while");
    };
    assert_eq!(while_expr.cond.text.as_deref(), Some("i < 3"));
}

#[test]
fn match_arms() {
    let Markup::ControlFlow(control_flow) = only(parse_ok(
        r#"@match v { Some(x) if x > 1 => { "big" } Some(_) => "small", None => p {} }"#,
    )) else {
        panic!("expected control flow");
    };
    let ControlFlowKind::Match(match_expr) = control_flow.kind else {
        panic!("expected @match");
    };
    assert_eq!(match_expr.arms.len(), 3);
    let first = &match_expr.arms[0];
    assert_eq!(first.pat.text.as_deref(), Some("Some(x)"));
    let (_, guard) = first.guard.as_ref().expect("guard");
    assert_eq!(guard.text.as_deref(), Some("x > 1"));
    assert!(first.comma.is_none());
    assert!(matches!(first.body, Markup::Block(_)));
    assert!(match_expr.arms[1].comma.is_some());
    assert!(matches!(match_expr.arms[2].body, Markup::Element(_)));
}

#[test]
fn let_in_block() {
    let Markup::Block(block) = only(parse_ok("{ @let x: u32 = 1; (x) }")) else {
        panic!("expected a block");
    };
    let Some(Markup::ControlFlow(control_flow)) = block.markups.markups.first() else {
        panic!("expected @let");
    };
    let ControlFlowKind::Let(local) = &control_flow.kind else {
        panic!("expected @let");
    };
    assert_eq!(local.text.as_deref(), Some("let x: u32 = 1;"));
}

#[test]
fn rust_text_keeps_inner_comments() {
    let Markup::Splice { expr, .. } = only(parse_ok("( a /* c */ + b )")) else {
        panic!("expected a splice");
    };
    assert_eq!(expr.text.as_deref(), Some("a /* c */ + b"));
    assert_eq!(expr.trivia, " ");
}

#[test]
fn trivia_is_attached_to_the_following_token() {
    let parsed = parse("/* lead */ p // x\n { }  // end");
    let element = element(only(parsed.template.markups.markups));
    let name = element.name.expect("named");
    let Some(HtmlNameFragment::Ident(ident)) = name.name.first() else {
        panic!("expected an identifier");
    };
    assert_eq!(ident.trivia, "/* lead */ ");
    let ElementBody::Block(block) = element.body else {
        panic!("expected a block");
    };
    assert_eq!(block.brace.open_trivia, " // x\n ");
    assert_eq!(block.brace.close_trivia, " ");
    assert_eq!(parsed.template.trailing, "  // end");
}

#[test]
fn positions_in_a_multi_line_template() {
    let source = "div {\n    p.note {\n        (value)\n    }\n}\n@if x { br; }";
    let parsed = parse(source);
    assert!(parsed.diagnostics.is_empty());
    let mut markups = parsed.template.markups.markups.into_iter();

    let div = element(markups.next().expect("div"));
    let ElementBody::Block(block) = div.body else {
        panic!("expected a block");
    };
    let close = block.brace.token.span.close();
    assert_eq!((close.start().line, close.start().column), (5, 0));
    let p = element(only(block.markups.markups));
    let Some(Attribute::Class {
        dot,
        name: HtmlNameOrMarkup::HtmlName(class),
        ..
    }) = p.attrs.first()
    else {
        panic!("expected a class");
    };
    assert_eq!(
        (dot.token.span.start().line, dot.token.span.start().column),
        (2, 5)
    );
    let Some(HtmlNameFragment::Ident(note)) = class.name.first() else {
        panic!("expected an identifier");
    };
    assert_eq!(note.token.span().byte_range(), 12..16);
    assert_eq!(&source[12..16], "note");
    let ElementBody::Block(block) = p.body else {
        panic!("expected a block");
    };
    let Markup::Splice { paren, .. } = only(block.markups.markups) else {
        panic!("expected a splice");
    };
    let open = paren.token.span.open();
    assert_eq!((open.start().line, open.start().column), (3, 8));

    let Some(Markup::ControlFlow(control_flow)) = markups.next() else {
        panic!("expected @if");
    };
    let at = control_flow.at.token.span;
    assert_eq!((at.start().line, at.start().column), (6, 0));
}

#[test]
fn diagnostic_positions() {
    let parsed = parse("p {\n    br /\n}");
    let diagnostic = only(parsed.diagnostics);
    assert_eq!(line_column(&diagnostic), (2, 7));
}

#[test]
fn end_of_input_errors_point_at_the_last_token() {
    let parsed = parse("p {}\np");
    let diagnostic = only(parsed.diagnostics);
    assert!(diagnostic.message.starts_with("unexpected end of input"));
    assert_eq!(line_column(&diagnostic), (2, 0));
}

#[test]
fn bad_markup_between_two_good_ones() {
    let parsed = parse(r#"p { "a" } div (name)="x" { } span { "b" }"#);
    assert_eq!(
        messages(&parsed.diagnostics),
        ["expected one of: identifier, literal, `.`, `#`, curly braces, `;`"]
    );
    let markups = parsed.template.markups.markups;
    assert_eq!(markups.len(), 3);
    assert!(matches!(markups[0], Markup::Element(_)));
    let Markup::Error(error) = &markups[1] else {
        panic!("expected an error node");
    };
    assert_eq!(error.text.as_deref(), Some(r#"div (name)="x" { }"#));
    assert!(!error.tokens.is_empty());
    assert!(matches!(markups[2], Markup::Element(_)));
}

#[test]
fn recovery_stops_after_a_semicolon() {
    let parsed = parse(r#"@unknown x; p {}"#);
    assert_eq!(parsed.diagnostics.len(), 1);
    let markups = parsed.template.markups.markups;
    assert_eq!(markups.len(), 2);
    let Markup::Error(error) = &markups[0] else {
        panic!("expected an error node");
    };
    assert_eq!(error.text.as_deref(), Some("@unknown x;"));
    assert!(matches!(markups[1], Markup::Element(_)));
}

#[test]
fn errors_in_nested_blocks_stay_local() {
    let parsed = parse(r#"div { p { (a b) br; "kept" } } span {}"#);
    assert_eq!(
        messages(&parsed.diagnostics),
        ["unexpected token, expected `)`"]
    );
    let markups = parsed.template.markups.markups;
    assert_eq!(markups.len(), 2);
    let div = element(markups.into_iter().next().expect("div"));
    let ElementBody::Block(div_block) = div.body else {
        panic!("expected a block");
    };
    let p = element(only(div_block.markups.markups));
    let ElementBody::Block(p_block) = p.body else {
        panic!("expected a block");
    };
    let inner = p_block.markups.markups;
    assert_eq!(inner.len(), 2);
    let Markup::Error(error) = &inner[0] else {
        panic!("expected an error node");
    };
    assert_eq!(error.text.as_deref(), Some("(a b) br;"));
    assert!(matches!(inner[1], Markup::Lit(_)));
}

#[test]
fn errors_in_attribute_blocks_stay_local() {
    let parsed = parse(r#"a href={ "x" b {} "y" } .{ c {} } { "body" }"#);
    assert_eq!(
        messages(&parsed.diagnostics),
        [
            "expected one of: curly braces, literal, parentheses, `@`, `;`",
            "expected one of: curly braces, literal, parentheses, `@`, `;`",
        ]
    );
    let a = element(only(parsed.template.markups.markups));
    assert_eq!(a.attrs.len(), 2);
    let Some(Attribute::Named {
        attr_type:
            AttributeType::Normal {
                value: Markup::Block(block),
                ..
            },
        ..
    }) = a.attrs.first()
    else {
        panic!("expected a block value");
    };
    let values: Vec<&Markup<NoElement>> = block.markups.markups.iter().collect();
    assert_eq!(values.len(), 3);
    assert!(matches!(values[1], Markup::Error(_)));
    assert!(matches!(a.body, ElementBody::Block(_)));
}

/// Diagnostics as `(message, byte range)`, asserting that none is reported twice.
fn unique_diagnostics(parsed: &Parsed) -> Vec<(String, std::ops::Range<usize>)> {
    let found: Vec<(String, std::ops::Range<usize>)> = parsed
        .diagnostics
        .iter()
        .map(|d| (d.message.clone(), d.span.byte_range()))
        .collect();
    for (index, diagnostic) in found.iter().enumerate() {
        assert!(
            !found[..index].contains(diagnostic),
            "diagnostic reported twice: {diagnostic:?} in {found:?}"
        );
    }
    found
}

/// Parses `source`, checks that it round trips and yields exactly one top-level markup,
/// an error node covering all of it, and returns the diagnostics.
fn skipped_whole(source: &str) -> Vec<(String, std::ops::Range<usize>)> {
    let parsed = parse(source);
    assert_eq!(print(&parsed.template), source);
    let diagnostics = unique_diagnostics(&parsed);
    let Markup::Error(error) = only(parsed.template.markups.markups) else {
        panic!("expected one error node for {source:?}");
    };
    assert_eq!(error.text.as_deref(), Some(source));
    diagnostics
}

#[test]
fn recovery_skips_class_and_attribute_blocks_of_the_failed_element() {
    assert_eq!(
        skipped_whole(r#"p .{"a"} .{42} %"#),
        [
            (
                r#"literal must be double-quoted: `"42"`"#.to_owned(),
                11..13
            ),
            (
                "expected one of: identifier, literal, `.`, `#`, curly braces, `;`".to_owned(),
                15..16
            ),
        ]
    );
    assert_eq!(
        skipped_whole(r#"p .{"a"} .x .y[1 2] { }"#),
        [("unexpected token, expected `]`".to_owned(), 17..18)]
    );
    assert_eq!(
        skipped_whole(r#"a (x) href={ "v" } #{ "i" } title= ; { "body" }"#),
        [(
            "expected one of: identifier, literal, `.`, `#`, curly braces, `;`".to_owned(),
            2..3
        )]
    );
}

#[test]
fn recovery_skips_the_whole_control_flow_construct() {
    let expected_brace = |range| vec![("expected curly braces".to_owned(), range)];
    assert_eq!(
        skipped_whole("@if a b { } @else { (z) }"),
        expected_brace(6..7)
    );
    assert_eq!(
        skipped_whole("@if a { } @else if b c { } @else { (z) }"),
        expected_brace(21..22)
    );
    assert_eq!(
        skipped_whole("@if let Foo { a } = (1 2) { }"),
        [("expected `,`".to_owned(), 23..24)]
    );
    assert_eq!(skipped_whole("@for Foo { a } in (1 2) { }").len(), 1);
    assert_eq!(skipped_whole("@match x { 1 => }").len(), 1);
}

#[test]
fn recovery_resumes_after_the_failed_markup() {
    let parsed = parse("@if a b { } @else { } p { } @match x { 1 => } span { } a (x) .{ } { } br;");
    assert_eq!(unique_diagnostics(&parsed).len(), 3);
    let kinds: Vec<&str> = parsed
        .template
        .markups
        .markups
        .iter()
        .map(|markup| match markup {
            Markup::Error(_) => "error",
            Markup::Element(_) => "element",
            _ => "other",
        })
        .collect();
    assert_eq!(
        kinds,
        ["error", "element", "error", "element", "error", "element"]
    );
}

fn named_type(attr: &Attribute) -> &AttributeType {
    match attr {
        Attribute::Named { attr_type, .. } => attr_type,
        other => panic!("expected a named attribute, got {other:?}"),
    }
}

/// `!` marks the leftover token. `syn` alone reports it only at the end of the input.
#[test]
fn leftover_tokens_inside_rust_code_stay_local() {
    for failed in [
        // Togglers and optional attributes, directly and in an index.
        "p.x[a !] { }",
        "p.x[a[b !]] { }",
        "p hidden[a !];",
        "p hidden[a[b !]];",
        "p title=[a !] { }",
        "p title=[a[b !]] { }",
        // Splices.
        "(a[b !]);",
        "(a[b[c !]]);",
        "(f(a[b !], c));",
        "(a[(b)][c !].d);",
        "(x as [T; n !]);",
        "p title=(a[b !]) { }",
        "p #(a[b !]) { }",
        "p #row-(a[b !]) { }",
        "p for=#(a[b !]) { }",
        "p aria-describedby=(#a #(b[c !])) { }",
        // Control flow heads.
        "@if a[b !] { } @else { }",
        "@for x in a[b !] { }",
        "@for (const { a[b !] }, d) in x { }",
        "@while a[b !] { }",
        "@match a[b !] { _ => { } }",
        "@match a { _ if b[c !] => { } }",
        "@match a { S { b: const { c[d !] } } => { } }",
        "@let x = a[b !];",
    ] {
        for template in [
            format!(r#"p {{ "before" }} {failed} p {{ "after" }}"#),
            format!(r#"div {{ p {{ "before" }} {failed} p {{ "after" }} }}"#),
        ] {
            let source = template.replace('!', "extra");
            let at = template.find('!').expect("marked");
            let parsed = parse(&source);
            assert_eq!(print(&parsed.template), source);
            assert_eq!(
                unique_diagnostics(&parsed),
                [(
                    "unexpected token, expected `]`".to_owned(),
                    at..at + "extra".len()
                )],
                "{source}"
            );
            let mut markups = parsed.template.markups.markups;
            if markups.len() == 1 {
                let ElementBody::Block(block) = element(only(markups)).body else {
                    panic!("expected a block for {source}");
                };
                markups = block.markups.markups;
            }
            let [Markup::Element(_), Markup::Error(error), Markup::Element(_)] = markups.as_slice()
            else {
                panic!("expected an error node between two elements for {source}: {markups:?}");
            };
            assert_eq!(error.text, Some(failed.replace('!', "extra")));
        }
    }
}

#[test]
fn a_leftover_token_in_an_index_keeps_the_markup_before() {
    let source = r#"p { "x" } (a[b c])"#;
    let parsed = parse(source);
    assert_eq!(print(&parsed.template), source);
    assert_eq!(
        unique_diagnostics(&parsed),
        [("unexpected token, expected `]`".to_owned(), 15..16)]
    );
    let markups = parsed.template.markups.markups;
    assert!(matches!(
        markups.as_slice(),
        [Markup::Element(_), Markup::Error(_)]
    ));

    let parsed = parse_tokens(quote! { p { "x" } (a[b c]) });
    assert_eq!(
        messages(&parsed.diagnostics),
        ["unexpected token, expected `]`"]
    );
    assert_eq!(parsed.template.markups.markups.len(), 2);
}

#[test]
fn leftover_tokens_inside_rust_code_stay_in_their_js_statement() {
    for failed in [
        "@f((a[b c]))",
        "$(a[b c]) = 1",
        "@post(R[b c])",
        "@f(#(a[b c]))",
        "@f(#row-(a[b c]))",
        "@f(x.g::<[u8; b c]>())",
        // An error in the body of an `if` fails the whole `if`.
        "if $a { $b = 1; @f((a[b c])) }",
    ] {
        let source = format!("p data-on:click=js!{{ $a = 1; {failed}; $b = 2 }} {{ }}");
        let parsed = parse(&source);
        assert_eq!(print(&parsed.template), source);
        let at = source.find("c]").expect("the leftover token");
        assert_eq!(
            unique_diagnostics(&parsed),
            [("unexpected token, expected `]`".to_owned(), at..at + 1)]
        );
        let p = element(only(parsed.template.markups.markups));
        let [
            Attribute::Named {
                attr_type: AttributeType::Js { js, .. },
                ..
            },
        ] = p.attrs.as_slice()
        else {
            panic!("expected one `js!` attribute for {source}");
        };
        let failed: Vec<bool> = js
            .block
            .stmts
            .iter()
            .map(|item| matches!(item.stmt, JsStmt::Error(_)))
            .collect();
        assert_eq!(failed, [false, true, false], "{source}");
    }

    // The body of a standalone `js!`.
    let parsed = js::parse_tokens(quote! { $a = 1; @f((a[b c])); $b = 2 });
    assert_eq!(
        messages(&parsed.diagnostics),
        ["unexpected token, expected `]`"]
    );
    assert_eq!(parsed.block.stmts.len(), 3);
}

/// The tokens of a macro call are not leftover tokens, also when a leftover elsewhere
/// makes the parser look for them.
#[test]
fn macro_bodies_next_to_a_leftover_token_are_valid() {
    for source in ["(m!(a b)) (x[y z])", "(vec![a; n]) (x[y z])"] {
        let parsed = parse(source);
        assert_eq!(print(&parsed.template), source);
        let at = source.find("z]").expect("the leftover token");
        assert_eq!(
            unique_diagnostics(&parsed),
            [("unexpected token, expected `]`".to_owned(), at..at + 1)]
        );
        assert!(matches!(
            parsed.template.markups.markups.as_slice(),
            [Markup::Splice { .. }, Markup::Error(_)]
        ));
    }
}

#[test]
fn leftover_tokens_in_js_and_in_the_template_are_both_reported() {
    let source = "p data-on:click=js!{ @f((a[b c])) } { (x[y z]) }";
    let parsed = parse(source);
    assert_eq!(print(&parsed.template), source);
    let message = "unexpected token, expected `]`".to_owned();
    assert_eq!(
        unique_diagnostics(&parsed),
        [(message.clone(), 29..30), (message, 43..44)]
    );
    let p = element(only(parsed.template.markups.markups));
    let AttributeType::Js { js, .. } = named_type(&p.attrs[0]) else {
        panic!("expected a `js!` value");
    };
    assert!(matches!(
        only(js.block.stmts.clone()).stmt,
        JsStmt::Error(_)
    ));
    let ElementBody::Block(block) = p.body else {
        panic!("expected a block");
    };
    assert!(matches!(only(block.markups.markups), Markup::Error(_)));
}

#[test]
fn a_failed_parse_does_not_affect_the_next_one() {
    fn valid() -> String {
        let parsed = parse_tokens(quote! { p.x[a[b]] { (m!(a b)) (f(c[d])) } });
        assert!(parsed.diagnostics.is_empty());
        format!("{:?}", parsed.template)
    }
    let fresh = std::thread::spawn(valid).join().expect("parses");
    let failed = parse_tokens(quote! { (x[y z]) });
    assert_eq!(failed.diagnostics.len(), 1);
    assert_eq!(valid(), fresh);
}

#[test]
fn recovery_corpus_reports_each_diagnostic_once() {
    let source = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/corpus/recovery.txt"
    ))
    .expect("corpus file exists");
    unique_diagnostics(&parse(&source));
}

#[test]
fn garbage_only_terminates() {
    for source in [
        "@ @ @",
        "= = =",
        "else",
        "#",
        "p.",
        "a href=",
        "@match x { 1 => }",
    ] {
        let parsed = parse(source);
        assert!(!parsed.diagnostics.is_empty(), "{source:?}");
        assert_eq!(print(&parsed.template), source);
    }
}

#[test]
fn doc_comments_become_an_error_node() {
    let source = "/// doc\np {}";
    let parsed = parse(source);
    assert!(!parsed.diagnostics.is_empty());
    assert!(matches!(
        parsed.template.markups.markups.first(),
        Some(Markup::Error(_))
    ));
    assert_eq!(print(&parsed.template), source);
}

#[test]
fn keyword_without_at() {
    let parsed = parse("if {}\nelse {}\nfor {}\nwhile {}\nmatch {}\nlet {}");
    let found: Vec<(String, Vec<String>)> = parsed
        .diagnostics
        .iter()
        .map(|d| (d.message.clone(), d.help.clone()))
        .collect();
    let expected: Vec<(String, Vec<String>)> = ["if", "else", "for", "while", "match", "let"]
        .iter()
        .map(|kw| {
            (
                format!("found keyword `{kw}`"),
                vec![format!("should this be `@{kw}`?")],
            )
        })
        .collect();
    assert_eq!(found, expected);
    assert_eq!(line_column(&parsed.diagnostics[2]), (3, 0));
    for markup in &parsed.template.markups.markups {
        let Markup::StrayKeyword { markup, .. } = markup else {
            panic!("expected a stray keyword, got {markup:?}");
        };
        assert!(matches!(**markup, Markup::Block(_)));
    }
}

#[test]
fn let_without_block() {
    let parsed = parse("p.@let x = 1; {\n    (x)\n}");
    let diagnostic = only(parsed.diagnostics);
    assert_eq!(
        diagnostic.message,
        "`@let` bindings are only allowed inside blocks"
    );
    assert_eq!(diagnostic.span.byte_range(), 2..3);
    assert_eq!(diagnostic.end_span.byte_range(), 12..13);
}

#[test]
fn void_element_slash() {
    let parsed = parse("br /\ninput type=\"text\" /");
    assert_eq!(parsed.diagnostics.len(), 2);
    for diagnostic in &parsed.diagnostics {
        assert_eq!(diagnostic.message, "void elements must use `;`, not `/`");
        assert_eq!(
            diagnostic.help,
            [
                "change this to `;`",
                "see https://github.com/lambda-fairy/maud/pull/315 for details"
            ]
        );
    }
    assert_eq!(line_column(&parsed.diagnostics[1]), (2, 18));
    for markup in parsed.template.markups.markups {
        assert!(matches!(element(markup).body, ElementBody::VoidSlash(_)));
    }
}

/// A `$x:literal` of a `macro_rules!` macro arrives in an invisible group.
#[test]
fn a_negative_number_from_a_macro_in_a_name() {
    let minus_two = Group::new(Delimiter::None, quote!(-2));
    let parsed = parse_tokens(quote!(.a-#minus_two;));
    assert!(parsed.diagnostics.is_empty());
    let element = element(only(parsed.template.markups.markups));
    let [
        Attribute::Class {
            name: HtmlNameOrMarkup::HtmlName(name),
            ..
        },
    ] = element.attrs.as_slice()
    else {
        panic!("expected one class");
    };
    assert_eq!(name.to_string(), "a--2");
}

#[test]
fn a_negative_number_keeps_its_source_text() {
    let parsed = parse("- /* c */ 2");
    assert_eq!(
        messages(&parsed.diagnostics),
        [r#"literal must be double-quoted: `"-2"`"#]
    );
    let Markup::Lit(lit) = only(parsed.template.markups.markups) else {
        panic!("expected a literal");
    };
    assert!(matches!(&lit.lit.node, Lit::Int(int) if int.base10_digits() == "-2"));
    assert_eq!(lit.lit.text.as_deref(), Some("- /* c */ 2"));
    assert_eq!(lit.value(), "");
}

#[test]
fn non_string_literals() {
    let parsed =
        parse("42\n42usize\n42.0\n'a'\nb\"a\"\nb'a'\ninput disabled=true;\ninput disabled=false;");
    assert_eq!(
        messages(&parsed.diagnostics),
        [
            r#"literal must be double-quoted: `"42"`"#,
            r#"literal must be double-quoted: `"42usize"`"#,
            r#"literal must be double-quoted: `"42.0"`"#,
            r#"literal must be double-quoted: `"a"`"#,
            "expected string",
            "expected string",
            "attribute value must be a string",
            "attribute value must be a string",
        ]
    );
    let bool_diagnostic = &parsed.diagnostics[6];
    assert_eq!(
        bool_diagnostic.help,
        [
            "to declare an empty attribute, omit the equals sign: `disabled`",
            "to toggle the attribute, use square brackets: `disabled[some_boolean_flag]`",
        ]
    );
    assert_eq!(line_column(bool_diagnostic), (7, 6));
    assert_eq!(bool_diagnostic.end_span.start().column, 15);

    // The original literal is kept; the rendered value is substituted.
    let Some(Markup::Lit(lit)) = parsed.template.markups.markups.first() else {
        panic!("expected a literal");
    };
    assert!(matches!(lit.lit.node, Lit::Int(_)));
    assert_eq!(lit.value(), "");
}

#[test]
fn duplicate_id_is_reported_and_the_element_kept() {
    let parsed = parse("p #a #b {}");
    let diagnostic = only(parsed.diagnostics);
    assert_eq!(diagnostic.message, "duplicate id (`#`) attribute specified");
    assert_eq!(diagnostic.span.byte_range(), 5..6);
    assert_eq!(diagnostic.end_span.byte_range(), 6..7);
    assert_eq!(
        element(only(parsed.template.markups.markups)).attrs.len(),
        2
    );
}

#[test]
fn maud_lookahead_messages() {
    let cases = [
        (
            "a href=",
            "unexpected end of input, expected one of: curly braces, literal, parentheses, `@`, `;`",
        ),
        (
            "p.",
            "unexpected end of input, expected one of: curly braces, literal, parentheses, `@`, `;`",
        ),
        (
            "p",
            "unexpected end of input, expected one of: identifier, literal, `.`, `#`, curly braces, `;`",
        ),
        (
            r#"a (name)="about:blank" {}"#,
            "expected one of: identifier, literal, `.`, `#`, curly braces, `;`",
        ),
        (
            "a href={ b {} } {}",
            "expected one of: curly braces, literal, parentheses, `@`, `;`",
        ),
        (
            "a href=.pinkie-pie {} {}",
            "expected one of: curly braces, literal, parentheses, `@`, `;`",
        ),
        (
            "@if true {} @else { a href={ b #if-else {} } {} }",
            "expected one of: curly braces, literal, parentheses, `@`, `;`",
        ),
        (
            "@match () { () => a href={ b #match {} } {} }",
            "expected one of: curly braces, literal, parentheses, `@`, `;`",
        ),
    ];
    for (source, message) in cases {
        let parsed = parse(source);
        assert_eq!(messages(&parsed.diagnostics), [message], "{source:?}");
    }
}

#[test]
fn elements_in_attributes_point_at_the_element() {
    let parsed = parse("a .{ b {} } {}");
    let diagnostic = only(parsed.diagnostics);
    assert_eq!(diagnostic.span.byte_range(), 5..6);
}

#[test]
fn macro_mode_has_no_trivia_and_prints_with_spaces() {
    let parsed = parse_tokens(quote! { p.a { "x" (y + 1) } br; });
    assert!(parsed.diagnostics.is_empty());
    assert!(!parsed.template.from_source);
    let Some(Markup::Element(p)) = parsed.template.markups.markups.first() else {
        panic!("expected an element");
    };
    let ElementBody::Block(block) = &p.body else {
        panic!("expected a block");
    };
    let Some(Markup::Splice { expr, .. }) = block.markups.markups.get(1) else {
        panic!("expected a splice");
    };
    assert!(expr.text.is_none());
    assert_eq!(print(&parsed.template), r#"p . a { "x" ( y + 1 ) } br ;"#);
}

#[test]
fn macro_mode_recovers_too() {
    let parsed = parse_tokens(quote! { p { (a b) } @nope; span {} });
    assert_eq!(parsed.diagnostics.len(), 2);
    assert_eq!(parsed.template.markups.markups.len(), 3);
}

#[test]
fn id_families_in_every_place() {
    // An element id: fragments, hyphens and holes, in any spacing.
    for source in [
        "div #user-(user)-access {}",
        "div #user - ( user ) - access {}",
    ] {
        let el = element(only(parse_ok(source)));
        let [attr] = el.attrs.as_slice() else {
            panic!("one attribute");
        };
        assert_eq!(element_id(attr), "#user-(user)-access", "{source}");
        let Attribute::Id {
            id: ElementId::Value(IdRefValue::Name(name)),
            ..
        } = attr
        else {
            panic!("a name");
        };
        assert!(name.has_holes());
        assert_eq!(name.holes().count(), 1);
        assert!(name.plain().is_none());
        let holes: Vec<_> = name
            .holes()
            .map(|hole| hole.expr.as_ref().map(|expr| expr.text.clone()))
            .collect();
        assert_eq!(holes, [Some(Some("user".to_owned()))]);
    }

    // A fixed id has no hole and converts to an `HtmlName`.
    let el = element(only(parse_ok("div #page-title {}")));
    let Attribute::Id {
        id: ElementId::Value(IdRefValue::Name(name)),
        ..
    } = &el.attrs[0]
    else {
        panic!("a name");
    };
    assert!(!name.has_holes());
    assert_eq!(name.plain().expect("plain").to_string(), "page-title");

    // A single reference and a list.
    let (_, attr_type) = only_attr_type("label for=#row-link-(task) {}");
    assert_eq!(single(&attr_type), "#row-link-(task)");
    let (_, attr_type) =
        only_attr_type("p aria-describedby=(#hint #theme-desc-(key) #a-(1)-(2)) {}");
    assert_eq!(
        items(&attr_type),
        ["#hint", "#theme-desc-(key)", "#a-(1)-(2)"]
    );
}

#[test]
fn id_family_holes_hold_any_expression_and_may_be_empty() {
    let el = element(only(parse_ok("div #row-(level.key())-(task + 1) {}")));
    assert_eq!(element_id(&el.attrs[0]), "#row-(level.key())-(task + 1)");

    // An empty hole parses (the check reports it).
    let el = element(only(parse_ok("div #task-() {}")));
    let Attribute::Id {
        id: ElementId::Value(IdRefValue::Name(name)),
        ..
    } = &el.attrs[0]
    else {
        panic!("a name");
    };
    assert!(name.holes().all(|hole| hole.expr.is_none()));
}

#[test]
fn a_hole_needs_a_hyphen_before_it() {
    // `#task(x)` is `#task` followed by a stray `(x)`: a parse error, not a family.
    let parsed = parse("div #task(x) {}");
    assert!(!parsed.diagnostics.is_empty());
    // Two holes side by side are an error that names the form.
    let parsed = parse("div #a-(1)(2) {}");
    assert!(
        parsed.diagnostics.iter().any(|d| d
            .message
            .contains("holes of an id family are separated by `-`")),
        "{:?}",
        parsed.diagnostics
    );
    // `#(x)` is the splice, `#(x)-a` a splice then a stray `-`.
    let el = element(only(parse_ok("div #(x) {}")));
    assert!(matches!(
        &el.attrs[0],
        Attribute::Id {
            id: ElementId::Value(IdRefValue::Splice { .. }),
            ..
        }
    ));
    assert!(!parse("div #(x)-a {}").diagnostics.is_empty());
}

#[test]
fn id_family_in_macro_mode() {
    let parsed = parse_tokens("div #task-(task) { }".parse().expect("lexes"));
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let (name, diagnostics) = locksley_syntax::parse_id_name(quote!(row - (level) - (task)));
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(name.expect("a name").to_string(), "row-(level)-(task)");
    let (_, diagnostics) = locksley_syntax::parse_id_name(quote!(row-(level) extra));
    assert_eq!(diagnostics.len(), 1);
}

#[test]
fn a_colon_continues_an_id_name_outside_js() {
    // The check reports the name; it is one id, with a help for the quoted form.
    let el = element(only(parse_ok("div #a:b {}")));
    assert_eq!(element_id(&el.attrs[0]), "#a:b");
    let (_, attr_type) = only_attr_type("label for=#a:b {}");
    assert_eq!(single(&attr_type), "#a:b");
}
