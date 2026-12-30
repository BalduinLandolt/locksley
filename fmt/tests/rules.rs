//! One test per formatting rule. Each case is a whole file; the helper also checks that
//! formatting the result again changes nothing.

use locksley_fmt::{FileError, Options, format_file};

fn fmt_width(source: &str, max_width: usize) -> String {
    let options = Options { max_width };
    let formatted = format_file(source, &options).expect("formats");
    assert!(formatted.problems.is_empty(), "{:?}", formatted.problems);
    let again = format_file(&formatted.output, &options).expect("formats again");
    assert_eq!(again.output, formatted.output, "not idempotent");
    formatted.output
}

fn fmt(source: &str) -> String {
    fmt_width(source, 100)
}

/// Asserts that formatting `input` gives `expected` and that `expected` is stable.
fn assert_fmt(input: &str, expected: &str) {
    assert_eq!(fmt(input), expected);
    assert_eq!(fmt(expected), expected);
}

#[test]
fn block_collapses_when_it_fits() {
    assert_fmt(
        "html! {\n    p   {\n  \"Hi, \"   (name) \"!\" }\n}\n",
        "html! {\n    p { \"Hi, \" (name) \"!\" }\n}\n",
    );
}

#[test]
fn block_expands_at_the_width_limit() {
    // `    p { "abc" }` is 15 chars.
    let input = "html! {\n    p { \"abc\" }\n}\n";
    assert_eq!(fmt_width(input, 15), input);
    assert_eq!(
        fmt_width(input, 14),
        "html! {\n    p {\n        \"abc\"\n    }\n}\n"
    );
}

#[test]
fn small_elements_inline_only_as_only_child() {
    assert_fmt(
        "html! {\n    li { a href=\"/\" { \"Home\" } }\n    tr { td { \"a\" } td { \"b\" } }\n}\n",
        "html! {\n    li { a href=\"/\" { \"Home\" } }\n    tr {\n        td { \"a\" }\n        td { \"b\" }\n    }\n}\n",
    );
}

#[test]
fn blank_lines_are_kept_once_and_prevent_collapse() {
    assert_fmt(
        "html! {\n    div {\n\n        \"a\"\n\n\n        \"b\"\n\n    }\n}\n",
        "html! {\n    div {\n        \"a\"\n\n        \"b\"\n    }\n}\n",
    );
}

#[test]
fn classes_attach_ids_get_a_space_and_togglers_attach() {
    assert_fmt(
        "html! {\n    a .btn .on [active] #(id) href=\"/\" checked [x] title= [t] .late {}\n}\n",
        "html! {\n    a.btn.on[active] #(id) href=\"/\" checked[x] title=[t] .late {}\n}\n",
    );
}

#[test]
fn ids_after_a_word_keep_a_space() {
    // `div#x` is a reserved prefix in Rust 2021 and later.
    assert_fmt(
        "html! {\n    div  #x.y {}\n}\n",
        "html! {\n    div #x.y {}\n}\n",
    );
}

#[test]
fn id_references_stay_glued() {
    // `#"x"` is a reserved guarded string in Rust 2024, so a quoted id keeps its space.
    assert_fmt(
        "html! {\n    label for = # new-title {}\n    label for=#\"x\" {}\n}\n",
        "html! {\n    label for=#new-title {}\n    label for=# \"x\" {}\n}\n",
    );
}

#[test]
fn id_families_print_glued() {
    // An element id, a single reference and a list item: the parts and the holes glued,
    // the hole expressions verbatim.
    assert_fmt(
        "html! {\n    div #task - (id) {}\n    a #user - ( user.id ) - access .x {}\n    label for = # row-link - (task) {}\n    p aria-describedby = ( #hint # price-desc - (key) ) {}\n}\n",
        "html! {\n    div #task-(id) {}\n    a #user-(user.id)-access.x {}\n    label for=#row-link-(task) {}\n    p aria-describedby=(#hint #price-desc-(key)) {}\n}\n",
    );
    // `js!` too.
    assert_fmt(
        "html! {\n    button data-on:click=js!{ @focusId(#user - (id) - access) } {}\n}\n",
        "html! {\n    button data-on:click=js!{ @focusId(#user-(id)-access) } {}\n}\n",
    );
    // Before the `:` of a conditional.
    assert_fmt(
        "html! {\n    p data-attr:aria-controls=js!{ $open?#row:#other - (id) } {}\n}\n",
        "html! {\n    p data-attr:aria-controls=js!{ $open ? #row : #other-(id) } {}\n}\n",
    );
    // In a wrapped head, and in a list that does not fit.
    let input = "html! {\n    button #row - (level.key()) - (task) data-on:click=(a_long_handler_name) aria-describedby=(#hint #price-desc-(key)) { \"x\" }\n}\n";
    let expected = "html! {\n    button #row-(level.key())-(task)\n        data-on:click=(a_long_handler_name)\n        aria-describedby=(#hint #price-desc-(key))\n    {\n        \"x\"\n    }\n}\n";
    assert_eq!(fmt_width(input, 60), expected);
    assert_eq!(fmt_width(expected, 60), expected);
}

#[test]
fn datastar_modifiers_print_glued() {
    assert_fmt(
        "html! {\n    input data-on:input__debounce. 300ms.leading = (e) data-on-intersect__threshold.25__once=(f);\n}\n",
        "html! {\n    input data-on:input__debounce.300ms.leading=(e) data-on-intersect__threshold.25__once=(f);\n}\n",
    );
    // After another tag, `."x"` is a class.
    assert_fmt(
        "html! {\n    x-y data-bind:tags__prop. \"selected-tags\" {}\n    p data-on-intersect__threshold.25 .\"md:flex\" {}\n}\n",
        "html! {\n    x-y data-bind:tags__prop.\"selected-tags\" {}\n    p data-on-intersect__threshold.25 .\"md:flex\" {}\n}\n",
    );
    // Signal paths in keys print glued.
    assert_fmt(
        "html! {\n    input data-bind : form.title;\n}\n",
        "html! {\n    input data-bind:form.title;\n}\n",
    );
}

#[test]
fn a_space_before_a_dot_in_a_data_name_stays() {
    // Classes come before attributes, so the `.` is part of the name; the space shows that
    // a class was meant.
    let kept = "html! {\n    div data-ignore__self .card {}\n    div data-indicator:busy .card.wide {}\n}\n";
    assert_fmt(kept, kept);
    // One space, whatever whitespace was there; none after the `.`.
    assert_fmt(
        "html! {\n    div data-ignore__self\n        .card {}\n    input data-on:input__debounce   . 300ms\t.leading=(e);\n    x-y data-bind:tags__prop . \"selected-tags\" {}\n}\n",
        "html! {\n    div data-ignore__self .card {}\n    input data-on:input__debounce .300ms .leading=(e);\n    x-y data-bind:tags__prop .\"selected-tags\" {}\n}\n",
    );
    // In a wrapped head, and with a comment instead of the space.
    let input = "html! {\n    div title=\"a long title\" data-ignore__self   .card {}\n    p data-ignore__self/* c */.card {}\n}\n";
    let expected = "html! {\n    div\n        title=\"a long title\"\n        data-ignore__self .card {}\n    p\n        data-ignore__self /* c */ .card {}\n}\n";
    assert_eq!(fmt_width(input, 40), expected);
    // Elsewhere a `.` starts a class, and names have no space.
    assert_fmt(
        "html! {\n    div .card - wide .x title = \"x\" {}\n}\n",
        "html! {\n    div.card-wide.x title=\"x\" {}\n}\n",
    );
}

#[test]
fn a_misordered_head_keeps_its_order() {
    // An id or class after a named attribute is a compile error (reported by the
    // macro); the formatter never reorders tokens, so it keeps the author's order.
    assert_fmt(
        "html! {\n    p title = \"x\"   .lead {}\n    p foo__bar .x #y {}\n}\n",
        "html! {\n    p title=\"x\" .lead {}\n    p foo__bar .x #y {}\n}\n",
    );
    let input =
        "html! {\n    p title=\"a fairly long title\" .lead lang=\"en\" #intro { \"x\" }\n}\n";
    let expected = "html! {\n    p\n        title=\"a fairly long title\"\n        .lead\n        lang=\"en\"\n        #intro\n    {\n        \"x\"\n    }\n}\n";
    assert_eq!(fmt_width(input, 40), expected);
    assert_eq!(fmt_width(expected, 40), expected);
}

#[test]
fn id_lists_have_one_space_between_items() {
    assert_fmt(
        "html! {\n    td headers = ( #a   #( b )\n        # \"c\" ) { (x) }\n}\n",
        "html! {\n    td headers=(#a #(b) # \"c\") { (x) }\n}\n",
    );
}

#[test]
fn a_single_id_reference_and_the_element_id_stay_apart() {
    assert_fmt(
        "html! {\n    p aria-labelledby = #a   #b { \"x\" }\n}\n",
        "html! {\n    p aria-labelledby=#a #b { \"x\" }\n}\n",
    );
}

#[test]
fn id_lists_that_do_not_fit_break_inside_the_parentheses() {
    let input = "html! {\n    p role=\"note\" aria-labelledby=(#heading #(sub) # \"legacy\") { \"x\" }\n}\n";
    let expected = "html! {\n    p\n        role=\"note\"\n        aria-labelledby=(\n            #heading\n            #(sub)\n            # \"legacy\"\n        )\n    {\n        \"x\"\n    }\n}\n";
    assert_eq!(fmt_width(input, 40), expected);
    assert_eq!(fmt_width(expected, 40), expected);
    // Author breaks inside a list are not kept: with room, it joins again.
    assert_eq!(
        fmt(expected),
        "html! {\n    p role=\"note\" aria-labelledby=(#heading #(sub) # \"legacy\") { \"x\" }\n}\n"
    );
}

#[test]
fn a_long_id_list_wraps_even_as_the_only_attribute() {
    // Measured by its first line (`aria-labelledby=(`), wrapping helps.
    let input = "html! {\n    p aria-labelledby=(#heading #subheading #help-text);\n}\n";
    let expected = "html! {\n    p\n        aria-labelledby=(\n            #heading\n            #subheading\n            #help-text\n        );\n}\n";
    assert_eq!(fmt_width(input, 36), expected);
    assert_eq!(fmt_width(expected, 36), expected);
}

#[test]
fn comments_in_an_id_list_break_the_list() {
    // Between items.
    assert_fmt(
        "html! {\n    p aria-labelledby=(#a /* then */ #b // last\n        #c) { \"z\" }\n}\n",
        "html! {\n    p\n        aria-labelledby=(\n            #a /* then */\n            #b // last\n            #c\n        )\n    {\n        \"z\"\n    }\n}\n",
    );
    // After `(`.
    assert_fmt(
        "html! {\n    p aria-labelledby=( // first\n        #a #b) { \"z\" }\n}\n",
        "html! {\n    p\n        aria-labelledby=( // first\n            #a\n            #b\n        )\n    {\n        \"z\"\n    }\n}\n",
    );
    assert_fmt(
        "html! {\n    p aria-labelledby=(/* first */ #a #b) { \"z\" }\n}\n",
        "html! {\n    p\n        aria-labelledby=( /* first */\n            #a\n            #b\n        )\n    {\n        \"z\"\n    }\n}\n",
    );
    // Before `)`.
    assert_fmt(
        "html! {\n    p aria-labelledby=(#a #b // end\n    ) { \"z\" }\n}\n",
        "html! {\n    p\n        aria-labelledby=(\n            #a\n            #b // end\n        )\n    {\n        \"z\"\n    }\n}\n",
    );
    assert_fmt(
        "html! {\n    p aria-labelledby=(#a #b\n        /* end */) { \"z\" }\n}\n",
        "html! {\n    p\n        aria-labelledby=(\n            #a\n            #b\n            /* end */\n        )\n    {\n        \"z\"\n    }\n}\n",
    );
}

#[test]
fn a_multi_line_splice_item_is_an_item_like_any_other() {
    let input = "html! {\n    p aria-labelledby=(#(match x {\n        A => a,\n        _ => b,\n    }) #c) { \"z\" }\n}\n";
    let expected = "html! {\n    p\n        aria-labelledby=(\n            #(match x {\n                A => a,\n                _ => b,\n            })\n            #c\n        )\n    {\n        \"z\"\n    }\n}\n";
    assert_fmt(input, expected);
}

#[test]
fn long_heads_wrap() {
    let input = "html! {\n    button.btn type=\"button\" aria-label=\"Close this\" { \"x\" }\n    input.f type=\"text\" name=\"title\";\n}\n";
    assert_eq!(
        fmt_width(input, 30),
        "html! {\n    button.btn\n        type=\"button\"\n        aria-label=\"Close this\"\n    {\n        \"x\"\n    }\n    input.f\n        type=\"text\"\n        name=\"title\";\n}\n"
    );
}

#[test]
fn a_last_value_that_spans_lines_overflows() {
    // A splice, and the body after its last line; an author's wrapped head joins too.
    let expected =
        "html! {\n    div.card title=\"x\" data-show=(cond(\n        a, b)) { \"x\" }\n}\n";
    assert_fmt(expected, expected);
    assert_fmt(
        "html! {\n    div.card\n        title=\"x\"\n        data-show=(cond(\n            a, b))\n    {\n        \"x\"\n    }\n}\n",
        expected,
    );
    // The only attribute, a nameless element, an empty body, no body, and a body that
    // expands at the element's indent.
    for source in [
        "html! {\n    p title=(f(\n        a,\n    )) {}\n}\n",
        "html! {\n    .card title=(f(\n        a,\n    )) {}\n}\n",
        "html! {\n    input #name.wide value=(f(\n        a,\n    ));\n}\n",
        "html! {\n    p title=(f(\n        a,\n    )) {\n        b { \"x\" }\n        \"y\"\n    }\n}\n",
    ] {
        assert_fmt(source, source);
    }
    // A string literal: its continuation lines stay as they are.
    assert_fmt(
        "html! {\n    p\n        lang=\"en\"\n        title=\"one\n  two\" { \"x\" }\n}\n",
        "html! {\n    p lang=\"en\" title=\"one\n  two\" { \"x\" }\n}\n",
    );
    // A raw string, a line continuation, an optional attribute, a comment in the Rust code,
    // and a string in a splice that moves left.
    for source in [
        "html! {\n    p title=r#\"one\n\"two\"\"# {}\n}\n",
        "html! {\n    p title=\"one \\\n        two\" {}\n}\n",
        "html! {\n    p title?=(f(\n        a,\n    )) {}\n}\n",
        "html! {\n    p title=(f( // why\n        a,\n    )) {}\n}\n",
    ] {
        assert_fmt(source, source);
    }
    assert_fmt(
        "fn f() {\n    let x = html! { p title=(f(\n        a)) {} };\n}\n",
        "fn f() {\n    let x = html! {\n        p title=(f(\n            a)) {}\n    };\n}\n",
    );
    assert_fmt(
        "html! {\n        p title=(f(\n            \"a\n  b\",\n        )) {}\n}\n",
        "html! {\n    p title=(f(\n        \"a\n  b\",\n    )) {}\n}\n",
    );
    // In a `@match` arm.
    let source = "html! {\n    @match x {\n        _ => p title=(f(\n            a,\n        )) { \"x\" },\n    }\n}\n";
    assert_fmt(source, source);
}

#[test]
fn a_value_that_spans_lines_wraps_the_head_otherwise() {
    for (input, expected) in [
        // Not the last attribute.
        (
            "p title=(f(\n        a)) lang=\"en\" {}",
            "p\n        title=(f(\n            a))\n        lang=\"en\" {}",
        ),
        // Not the only one (`b` keeps its distance to the line it started on).
        (
            "p title=(f(\n        a)) lang=(g(\n        b)) {}",
            "p\n        title=(f(\n            a))\n        lang=(g(\n        b)) {}",
        ),
        // A comment in the head, in the splice or before the body.
        (
            "p /* c */ title=(f(\n        a)) {}",
            "p /* c */\n        title=(f(\n            a)) {}",
        ),
        (
            "p title=(/* c */ f(\n        a)) {}",
            "p\n        title=( /* c */ f(\n            a)) {}",
        ),
        (
            "p title=(f(\n        a)) /* c */ {}",
            "p\n        title=(f(\n            a)) /* c */ {}",
        ),
        (
            "input value=(f(\n        a)) /* c */;",
            "input\n        value=(f(\n            a)) /* c */ ;",
        ),
        // An id reference, an option and a `js!` value.
        (
            "label for=#(f(\n        a)) {}",
            "label\n        for=#(f(\n            a)) {}",
        ),
        (
            "p title=[f(\n        a)] {}",
            "p\n        title=[f(\n            a)] {}",
        ),
        (
            "p data-show=js!{ (f(\n        a)) } {}",
            "p\n        data-show=js!{\n            (f(\n                a))\n        } {}",
        ),
    ] {
        let wrap = |element: &str| format!("html! {{\n    {element}\n}}\n");
        assert_fmt(&wrap(input), &wrap(expected));
    }
    // The line up to the value's first line break has to fit.
    let overflows = "html! {\n    p lang=\"en\" title=(f(\n        a)) {}\n}\n";
    assert_eq!(fmt_width(overflows, 25), overflows);
    assert_eq!(
        fmt_width(overflows, 24),
        "html! {\n    p\n        lang=\"en\"\n        title=(f(\n            a)) {}\n}\n"
    );
}

#[test]
fn the_last_line_of_an_overflowing_value_has_to_fit() {
    // With what follows it: ` {`, ` {}`, `;` and the comma of a `@match` arm.
    let y = "y".repeat(20);
    for (source, fits, wrapped) in [
        (
            format!("html! {{\n    p title=\"a\n{y}\" {{\n        \"x\"\n    }}\n}}\n"),
            23,
            format!(
                "html! {{\n    p\n        title=\"a\n{y}\"\n    {{\n        \"x\"\n    }}\n}}\n"
            ),
        ),
        (
            format!("html! {{\n    p title=\"a\n{y}\" {{}}\n}}\n"),
            24,
            format!("html! {{\n    p\n        title=\"a\n{y}\" {{}}\n}}\n"),
        ),
        (
            format!("html! {{\n    input value=\"a\n{y}\";\n}}\n"),
            22,
            format!("html! {{\n    input\n        value=\"a\n{y}\";\n}}\n"),
        ),
        (
            format!(
                "html! {{\n    @match x {{\n        _ => p title=\"a\n{y}\" {{}},\n    }}\n}}\n"
            ),
            25,
            format!(
                "html! {{\n    @match x {{\n        _ => p\n            title=\"a\n{y}\" {{}},\n    }}\n}}\n"
            ),
        ),
        (
            format!("html! {{\n    @match x {{\n        _ => br dir=\"a\n{y}\";,\n    }}\n}}\n"),
            23,
            format!(
                "html! {{\n    @match x {{\n        _ => br\n            dir=\"a\n{y}\";,\n    }}\n}}\n"
            ),
        ),
        // A splice, measured at the indent it gets.
        (
            format!("html! {{\n    p title=(f(\n        {y})) {{}}\n}}\n"),
            33,
            format!("html! {{\n    p\n        title=(f(\n            {y})) {{}}\n}}\n"),
        ),
    ] {
        assert_eq!(fmt_width(&source, fits), source);
        assert_eq!(fmt_width(&wrapped, fits), source);
        assert_eq!(fmt_width(&source, fits - 1), wrapped);
        assert_eq!(fmt_width(&wrapped, fits - 1), wrapped);
    }
    // A body that fits on the last line collapses there; else it expands, if ` {` fits.
    let collapsed = format!("html! {{\n    p title=\"a\n{y}\" {{ \"x\" }}\n}}\n");
    let expanded = format!("html! {{\n    p title=\"a\n{y}\" {{\n        \"x\"\n    }}\n}}\n");
    assert_eq!(fmt_width(&expanded, 29), collapsed);
    assert_eq!(fmt_width(&collapsed, 28), expanded);
    // At the default width: the ` {` would be the 101st column.
    let y = "y".repeat(98);
    assert_fmt(
        &format!("html! {{\n    p title=\"a\n{y}\" {{ \"x\" (y) }}\n}}\n"),
        &format!(
            "html! {{\n    p\n        title=\"a\n{y}\"\n    {{\n        \"x\" (y)\n    }}\n}}\n"
        ),
    );
    // A line in the middle is the author's and does not count.
    let long = "y".repeat(120);
    let source = format!("html! {{\n    p title=\"a\n{long}\nb\" {{ \"x\" }}\n}}\n");
    assert_fmt(&source, &source);
}

#[test]
fn a_single_attribute_that_cannot_fit_does_not_wrap() {
    let input = "html! {\n    path d=\"M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4\" {}\n}\n";
    assert_eq!(fmt_width(input, 40), input);
}

#[test]
fn leading_ids_and_classes_do_not_count_as_movable_attributes() {
    // The leading run stays on the first line when the head wraps, so with one named
    // attribute that cannot fit, wrapping cannot help: an id (preceded by a space) and a
    // class (attached) behave the same.
    for head in ["p #main", "p.x", "p.x #main.y"] {
        let input = format!(
            "html! {{\n    {head} title=\"Enter the holiday weeks and the weekends\" {{}}\n}}\n"
        );
        assert_eq!(fmt_width(&input, 40), input, "{head}");
    }
}

#[test]
fn if_chains() {
    assert_fmt(
        "html! {\n    @if a { \"x\" }\n    @else { \"y\" }\n}\n",
        "html! {\n    @if a { \"x\" } @else { \"y\" }\n}\n",
    );
    assert_fmt(
        "html! {\n    @if a { \"x\" } @else if b { \"y\" } @else { \"z\" }\n}\n",
        "html! {\n    @if a {\n        \"x\"\n    } @else if b {\n        \"y\"\n    } @else {\n        \"z\"\n    }\n}\n",
    );
}

#[test]
fn for_while_and_let() {
    assert_fmt(
        "html! {\n    @for x in xs {li{(x)}}\n    @while go() { @let y=1; (y) }\n}\n",
        "html! {\n    @for x in xs { li { (x) } }\n    @while go() {\n        @let y=1;\n        (y)\n    }\n}\n",
    );
}

#[test]
fn match_arms_keep_their_commas_and_guards() {
    assert_fmt(
        "html! {\n    @match x { A => \"a\", B(n) if n > 1 => { b { (n) } } C => {} }\n}\n",
        "html! {\n    @match x {\n        A => \"a\",\n        B(n) if n > 1 => { b { (n) } }\n        C => {}\n    }\n}\n",
    );
}

#[test]
fn semicolons_attach_to_the_previous_child() {
    assert_fmt(
        "html! {\n    div { \"one\" ; \"two\" }\n}\n",
        "html! {\n    div { \"one\"; \"two\" }\n}\n",
    );
}

#[test]
fn comments_between_children() {
    assert_fmt(
        "html! {\n    // first\n    p { \"a\" } // trailing\n    /* own */ p { \"b\" }\n    div { /* in */ }\n    // last\n}\n",
        "html! {\n    // first\n    p { \"a\" } // trailing\n    /* own */\n    p { \"b\" }\n    div {\n        /* in */\n    }\n    // last\n}\n",
    );
}

#[test]
fn comments_in_heads_and_parens() {
    assert_fmt(
        "html! {\n    input type=\"x\" /* c */ checked;\n    span { ( /* p */ x) }\n}\n",
        "html! {\n    input\n        type=\"x\" /* c */\n        checked;\n    span {\n        ( /* p */ x)\n    }\n}\n",
    );
}

#[test]
fn line_comment_in_a_head() {
    assert_fmt(
        "html! {\n    div.x // note\n    .y { \"e\" }\n}\n",
        "html! {\n    div.x // note\n        .y\n    {\n        \"e\"\n    }\n}\n",
    );
}

#[test]
fn multi_line_fragments_move_with_their_line() {
    assert_fmt(
        "html! {\n        @let x = f(\n            1,\n        );\n}\n",
        "html! {\n    @let x = f(\n        1,\n    );\n}\n",
    );
}

#[test]
fn multi_line_string_literals_keep_their_content() {
    assert_fmt(
        "html! {\n        (f(\"a\n  b\",\n            1))\n}\n",
        "html! {\n    (f(\"a\n  b\",\n        1))\n}\n",
    );
}

#[test]
fn fragments_stay_verbatim_without_enough_spaces() {
    let input = "fn f() {\n    html! {\n            @let x = f(\n  1);\n    }\n}\n";
    assert_eq!(
        fmt(input),
        "fn f() {\n    html! {\n        @let x = f(\n  1);\n    }\n}\n"
    );
}

#[test]
fn top_level_shape() {
    // One line stays one line when it fits, control flow included.
    assert_fmt(
        "x(html! {  span.a{(x)} });\n",
        "x(html! { span.a { (x) } });\n",
    );
    assert_fmt("html! { @if a { (x) } }\n", "html! { @if a { (x) } }\n");
    // Several lines stay several lines.
    assert_fmt(
        "x(html! {\n  span { (x) } });\n",
        "x(html! {\n    span { (x) }\n});\n",
    );
    // A one-line body that does not fit expands.
    assert_eq!(
        fmt_width("html! { p { \"long text\" } }\n", 20),
        "html! {\n    p {\n        \"long text\"\n    }\n}\n"
    );
    // Empty bodies.
    assert_fmt("html! {\n\n}\n", "html! {}\n");
}

#[test]
fn discovery() {
    let input = "a(html!{p{}}); b(locksley::html!{p{}}); c(::locksley::html_lazy!{p{}});\nd(maud::html!{p{}}); e(html!(p{})); f(html![p{}]); g(x::locksley::html!{p{}});\nmacro_rules! m { () => { html!{p{}} } }\nvec![h(html!{i{}})];\n";
    assert_eq!(
        fmt(input),
        // Only the brace groups change (`html!{` keeps its missing space).
        "a(html!{ p {} }); b(locksley::html!{ p {} }); c(::locksley::html_lazy!{ p {} });\nd(maud::html!{p{}}); e(html!(p{})); f(html![p{}]); g(x::locksley::html!{p{}});\nmacro_rules! m { () => { html!{p{}} } }\nvec![h(html!{ i {} })];\n"
    );
}

#[test]
fn the_macros_of_maud_stay_verbatim() {
    let input = "use maud::{html, html_lazy};\na(html!{p{}}); b(html_lazy!{p{}});\n";
    assert_eq!(fmt(input), input);
}

#[test]
fn nested_templates_stay_verbatim() {
    assert_fmt(
        "html! {\n    div { (f(html!{b{\"x\"}})) }\n}\n",
        "html! {\n    div { (f(html!{b{\"x\"}})) }\n}\n",
    );
}

#[test]
fn parse_errors_are_reported_and_left_unchanged() {
    let input = "fn f() {\n    html! {\n        p   { \"a\" }\n        input type=;\n    }\n    html! { b{\"ok\"} }\n}\n";
    let formatted = format_file(input, &Options::default()).expect("formats");
    assert_eq!(
        formatted.output,
        "fn f() {\n    html! {\n        p   { \"a\" }\n        input type=;\n    }\n    html! { b { \"ok\" } }\n}\n"
    );
    assert_eq!(formatted.problems.len(), 1, "{:?}", formatted.problems);
    assert_eq!(formatted.problems[0].line, 4);
}

#[test]
fn a_negative_number_as_a_value_is_reported_and_left_unchanged() {
    for value in ["- 2", "-  /* c */  2.5"] {
        let input = format!("html! {{\n    p   title={value} {{ {value} }}\n}}\n");
        let formatted = format_file(&input, &Options::default()).expect("formats");
        assert_eq!(formatted.output, input);
        let messages: Vec<&str> = formatted
            .problems
            .iter()
            .map(|problem| problem.message.as_str())
            .collect();
        assert_eq!(messages.len(), 2, "{messages:?}");
        for message in messages {
            assert!(
                message.starts_with("literal must be double-quoted"),
                "{message}"
            );
        }
    }
}

#[test]
fn problem_positions_refer_to_the_input() {
    // The first template loses two lines; the problem still points into the input.
    let input = "html! {\n    p {\n        \"a\"\n    }\n}\nhtml! {\n    input type=;\n}\n";
    let formatted = format_file(input, &Options::default()).expect("formats");
    assert_eq!(
        formatted.output,
        "html! {\n    p { \"a\" }\n}\nhtml! {\n    input type=;\n}\n"
    );
    assert_eq!(formatted.problems.len(), 1, "{:?}", formatted.problems);
    assert_eq!(formatted.problems[0].line, 7);
}

#[test]
fn templates_see_earlier_templates_on_their_line() {
    // The second template starts on the line where the first one ends; it is laid out
    // against the first one's new last line.
    assert_fmt(
        "let x = g(html! {\n    p { \"a\" }\n        }, html! {\n    p {\"b\"}\n});\n",
        "let x = g(html! {\n    p { \"a\" }\n}, html! {\n    p { \"b\" }\n});\n",
    );
    // Two one-line templates on one line: the second one's new width counts for the first.
    let input = "    let a = (html! { p { \"aaaaaaaaaaaaaaaaaaaaa\" }      }, html! { p {\"bbbbbbbbbbbbbbbbbbbbbbbbb\"} });\n";
    assert_eq!(
        fmt(input),
        "    let a = (html! { p { \"aaaaaaaaaaaaaaaaaaaaa\" } }, html! { p { \"bbbbbbbbbbbbbbbbbbbbbbbbb\" } });\n"
    );
}

#[test]
fn deep_nesting_is_reported_not_a_crash() {
    let nested = |depth: usize| {
        format!(
            "fn f() {{ html! {{ {}{} }} }}\n",
            "p { ".repeat(depth),
            "} ".repeat(depth)
        )
    };
    // 120 levels format (on the formatter's own large stack).
    let ok = format_file(&nested(120), &Options::default()).expect("formats");
    assert!(ok.problems.is_empty(), "{:?}", ok.problems);
    // Beyond the limit: reported and left unchanged.
    let input = nested(locksley_fmt::MAX_DEPTH + 1);
    let deep = format_file(&input, &Options::default()).expect("formats");
    assert_eq!(deep.output, input);
    assert_eq!(deep.problems.len(), 1);
    assert!(deep.problems[0].message.contains("nested more than"));
}

#[test]
fn tab_indentation_is_reported() {
    let input = "fn f() {\n\thtml! {\n\t    p {}\n\t}\n}\n";
    let formatted = format_file(input, &Options::default()).expect("formats");
    assert_eq!(formatted.output, input);
    assert_eq!(formatted.problems.len(), 1);
    assert!(formatted.problems[0].message.contains("tab indentation"));
}

#[test]
fn a_digit_dot_digit_never_forms_a_float() {
    // `.a-1.2` would lex as `a-1` followed by the float `1.2`.
    assert_fmt(
        "html! {\n    div.a-1  .2 {}\n}\n",
        "html! {\n    div.a-1 .2 {}\n}\n",
    );
}

/// Asserts that a template with the one line `input` formats to the one line `expected`.
fn assert_fmt_line(input: &str, expected: &str) {
    let wrap = |line: &str| format!("html! {{\n    {line}\n}}\n");
    assert_fmt(&wrap(input), &wrap(expected));
}

#[test]
fn an_integer_and_a_dot_never_form_a_float() {
    // Rust reads `2.` as a float unless a name follows.
    for (input, expected) in [
        ("p.mt-2 ./* c */ on {}", "p.mt-2 . /* c */ on {}"),
        ("p.mt-2 ./* c */ (x) {}", "p.mt-2 . /* c */ (x) {}"),
        ("p.mt-2  .(x) .(y) {}", "p.mt-2 .(x).(y) {}"),
        ("p.mt-2  .\"on\" {}", "p.mt-2 .\"on\" {}"),
        ("p.mt-2  .{ \"on\" } {}", "p.mt-2 .{ \"on\" } {}"),
        ("p.mt-1_0  .(x) {}", "p.mt-1_0 .(x) {}"),
        ("p.h1.2 .(x) {}", "p.h1.2 .(x) {}"),
        ("p #a-2 ./* c */ on {}", "p #a-2 . /* c */ on {}"),
        ("p #a-2  .(x) {}", "p #a-2 .(x) {}"),
        // rustc rejects `0x1.` as a hexadecimal float.
        ("p.a-0x1f  .(x) {}", "p.a-0x1f .(x) {}"),
        ("p.a-0b1  .(x) {}", "p.a-0b1 .(x) {}"),
    ] {
        assert_fmt_line(input, expected);
    }
    assert_fmt(
        "html! {\n    p.mt-2 .\n    // c\n    on {}\n}\n",
        "html! {\n    p.mt-2 .\n        // c\n        on {}\n}\n",
    );
}

#[test]
fn a_dot_stays_glued_where_no_float_can_form() {
    for (input, expected) in [
        ("p.mt-2 . on {}", "p.mt-2.on {}"),
        ("p.h2 .(x) {}", "p.h2.(x) {}"),
        ("p.h2 ./* c */ on {}", "p.h2. /* c */ on {}"),
        ("h2 .1 {}", "h2.1 {}"),
        ("p.a-2px .(x) {}", "p.a-2px.(x) {}"),
        ("p.a-2u8 .(x) {}", "p.a-2u8.(x) {}"),
        ("p.a-0xf .on {}", "p.a-0xf.on {}"),
        ("p.mt-2[a] .(x) {}", "p.mt-2[a].(x) {}"),
    ] {
        assert_fmt_line(input, expected);
    }
}

#[test]
fn quoted_tags_after_numbers() {
    for (input, expected) in [
        (
            "x-y data-bind:tag2__prop.  \"sel\" {}",
            "x-y data-bind:tag2__prop.\"sel\" {}",
        ),
        (
            "x-y data-bind:item-2__prop.  \"sel\" {}",
            "x-y data-bind:item-2__prop.\"sel\" {}",
        ),
        (
            "x-y data-bind:n__event.x-2__prop.  \"sel\" {}",
            "x-y data-bind:n__event.x-2__prop.\"sel\" {}",
        ),
        // A class: glued, `25.` would be a float.
        (
            "p data-on-intersect__threshold.25  .\"sel\" {}",
            "p data-on-intersect__threshold.25 .\"sel\" {}",
        ),
        (
            "p data-x__y.25__  .\"sel\" {}",
            "p data-x__y.25__ .\"sel\" {}",
        ),
    ] {
        assert_fmt_line(input, expected);
        assert_fmt_line(expected, expected);
    }
}

#[test]
fn colons_in_names_are_glued() {
    for (input, expected) in [
        ("a: :b {}", "a::b {}"),
        ("p for=#a: :b {}", "p for=#a::b {}"),
        ("p for=(#a: :b) {}", "p for=(#a::b) {}"),
        (
            "p aria-labelledby=(#a: :b  #c) {}",
            "p aria-labelledby=(#a::b #c) {}",
        ),
    ] {
        assert_fmt_line(input, expected);
    }
}

#[test]
fn a_generic_list_may_touch_the_next_operator() {
    // The `>` of `<u8>` and the operator after it are apart in the output.
    for (input, expected) in [
        (
            "p data-show=js!{ Flag::<u8>==$a } {}",
            "p data-show=js!{ Flag::<u8> == $a } {}",
        ),
        (
            "p data-show=js!{ Flag::<Vec<u8>>>=1 } {}",
            "p data-show=js!{ Flag::<Vec<u8>> >= 1 } {}",
        ),
        (
            "p data-show=js!{ Flag::<u8>>1 } {}",
            "p data-show=js!{ Flag::<u8> > 1 } {}",
        ),
        (
            "p data-show=js!{ $a==m::F::<u8>&&$b } {}",
            "p data-show=js!{ $a == m::F::<u8> && $b } {}",
        ),
    ] {
        assert_fmt_line(input, expected);
    }
    assert_fmt(
        "html! {\n    @match x {\n        None::<u8>=> \"a\",\n        y if y==f::<Vec<u8>>=> {}\n    }\n}\n",
        "html! {\n    @match x {\n        None::<u8> => \"a\",\n        y if y==f::<Vec<u8>> => {}\n    }\n}\n",
    );
}

#[test]
fn numbers_and_dots_in_js() {
    for (input, expected) in [
        (
            "p data-text=js!{ 2 . max(1) } {}",
            "p data-text=js!{ 2.max(1) } {}",
        ),
        // The `.` of a float literal belongs to it: `1..max` would be a range.
        (
            "p data-text=js!{ 1. . max(2.) } {}",
            "p data-text=js!{ 1. .max(2.) } {}",
        ),
        (
            "p data-text=js!{ 2 ./* c */ max(1) } {}",
            "p\n        data-text=js!{\n            2 . /* c */ max(1)\n        } {}",
        ),
    ] {
        assert_fmt_line(input, expected);
    }
}

#[test]
fn whitespace_is_what_rust_treats_as_whitespace() {
    for c in "\u{b}\u{c}\u{85}\u{200e}\u{200f}\u{2028}\u{2029}".chars() {
        assert_fmt_line(&format!("p{c}{{ \"a\"{c}}}{c}"), "p { \"a\" }");
        assert_fmt_line(&format!("p {{ \"{c}\" }}"), &format!("p {{ \"{c}\" }}"));
    }
}

#[test]
fn unusual_whitespace_at_the_end_of_a_comment_is_kept() {
    for c in ['\u{a0}', '\u{3000}', '\u{200e}', '\u{200f}', '\u{2028}'] {
        assert_fmt(
            &format!("html! {{\n    p  {{}} // a{c}  \n}}\n"),
            &format!("html! {{\n    p {{}} // a{c}\n}}\n"),
        );
    }
}

#[test]
fn characters_that_are_no_whitespace_in_rust_are_reported() {
    // `char::is_whitespace` accepts these and `proc-macro2` skips them; rustc does not.
    for c in ['\u{a0}', '\u{1680}', '\u{2003}', '\u{202f}', '\u{3000}'] {
        for line in [
            format!("p  /* c */{c}{{ \"a\" }}"),
            format!("p  {{ (f({c}x)) }}"),
        ] {
            let input = format!("html! {{\n    {line}\n}}\n");
            let formatted = format_file(&input, &Options::default()).expect("lexes");
            assert_eq!(formatted.output, input);
            let [problem] = &formatted.problems[..] else {
                panic!("{:?}", formatted.problems);
            };
            let column = 5 + line
                .chars()
                .position(|other| other == c)
                .expect("in the line");
            assert_eq!((problem.line, problem.column), (2, column));
            assert_eq!(
                problem.message,
                format!(
                    "U+{:04X} is not whitespace in Rust; the template is left unchanged",
                    u32::from(c)
                )
            );
        }
        // Text is no trivia.
        assert_fmt_line(
            &format!("p  {{ \"{c}\" }} /* {c} */"),
            &format!("p {{ \"{c}\" }} /* {c} */"),
        );
    }
}

#[test]
fn files_that_cannot_be_formatted() {
    let options = Options::default();
    assert_eq!(
        format_file("html! { p {} }\r\n", &options).err(),
        Some(FileError::CarriageReturn)
    );
    assert_eq!(
        format_file("\u{feff}html! { p {} }\n", &options).err(),
        Some(FileError::ByteOrderMark)
    );
    assert!(matches!(
        format_file("html! { p { }\n", &options),
        Err(FileError::Lex { .. })
    ));
    // A stray closing delimiter has a position.
    assert!(matches!(
        format_file("fn f() {}\n  )\n", &options),
        Err(FileError::Lex {
            line: Some(2),
            column: Some(3),
            ..
        })
    ));
}

fn lex_error(source: &str) -> (usize, usize, String) {
    match format_file(source, &Options::default()) {
        Err(FileError::Lex {
            line: Some(line),
            column: Some(column),
            message,
        }) => (line, column, message),
        other => panic!("{source}: {other:?}"),
    }
}

#[test]
fn a_quoted_id_with_a_space_before_the_hash_is_formatted() {
    assert_fmt_line("p #\"x\" {}", "p # \"x\" {}");
    assert_fmt_line("p # \"x\" {}", "p # \"x\" {}");
}

#[test]
fn reserved_prefixes_are_explained() {
    let space_or_close = |prefix: &str, next: char| {
        format!(
            "`{prefix}` is read as a reserved prefix (Rust 2021): write a space before `{next}`, \
             or close the string before it"
        )
    };
    for (source, position, message) in [
        (
            "html! { section#main {} }\n",
            (1, 9),
            space_or_close("section#", '#'),
        ),
        ("html! { p# \"x\" {} }\n", (1, 9), space_or_close("p#", '#')),
        (
            "html! { \"é\" sectiön#main {} }\n",
            (1, 13),
            space_or_close("sectiön#", '#'),
        ),
        // Elements named like the prefix of a literal.
        ("html! { b#main {} }\n", (1, 9), space_or_close("b#", '#')),
        ("html! { br#main; }\n", (1, 9), space_or_close("br#", '#')),
        // rustc accepts `'a"s"`; `proc-macro2` does not.
        (
            "html! { p {} }\nm!('a\"s\");\n",
            (2, 5),
            space_or_close("a\"", '"'),
        ),
        // The string that is not closed is in the first line.
        (
            "html! { p title=\"a {} }\nhtml! { p title=\"btn wide\" {} }\n",
            (2, 22),
            space_or_close("wide\"", '"'),
        ),
        (
            "html! { p title=\"a {} }\nhtml! { a href=\"/books#top\" {} }\n",
            (2, 18),
            space_or_close("books#", '#'),
        ),
        (
            "html! { p title='btn wide' {} }\n",
            (1, 22),
            "`wide'` is read as a reserved prefix (Rust 2021): write a space before `'`, or write \
             strings in double quotes"
                .to_owned(),
        ),
    ] {
        let (line, column) = position;
        assert_eq!(lex_error(source), (line, column, message), "{source}");
    }
}

#[test]
fn other_lex_errors_keep_the_message_of_the_lexer() {
    for source in [
        "html! { p {} }\n  )\n",
        "html! { p.a-0x1.(x) {} }\n",
        "f(b\"\\xZZ\");\n",
        "f(b'ab');\n",
        "f(c\"a\\0\");\n",
        "html! { p { \"a } }\n",
        "f(b\"a);\n",
        "f(r\"a);\n",
        "f(br\"a);\n",
        "f(cr\"a);\n",
        "f(cr#\"a);\n",
        "f(r#\"a);\n",
        "f(br#\"a);\n",
        "f(r#self);\n",
    ] {
        let expected = source.parse::<proc_macro2::TokenStream>().err();
        let expected = expected.expect("does not lex").to_string();
        assert_eq!(lex_error(source).2, expected, "{source}");
    }
}

#[test]
fn large_templates_are_reported_not_a_crash() {
    let options = Options::default();
    let too_large = |source: String| {
        let formatted = format_file(&source, &options).expect("formats");
        assert_eq!(formatted.output, source);
        assert_eq!(formatted.problems.len(), 1, "{:?}", formatted.problems);
        assert!(formatted.problems[0].message.contains("too large"));
    };
    // Each `!` is one level of parser recursion; each `@else if` one level of the printer.
    too_large(format!("html! {{ ({}x) }}\n", "!".repeat(100_000)));
    too_large(format!(
        "html! {{ @if a {{ \"x\" }} {}@else {{ \"z\" }} }}\n",
        "@else if b { \"y\" } ".repeat(50_000)
    ));
    // Just below the limit still formats.
    let below = format!(
        "html! {{ ({}x) }}\n",
        "!".repeat(locksley_fmt::MAX_TOKENS - 10)
    );
    let formatted = format_file(&below, &options).expect("formats");
    assert!(formatted.problems.is_empty(), "{:?}", formatted.problems);
}

#[test]
fn deep_nesting_outside_templates_is_fine() {
    let source = format!(
        "fn f() {{ {}{} }}\nhtml! {{ p{{}} }}\n",
        "(".repeat(200_000),
        ")".repeat(200_000)
    );
    let formatted = format_file(&source, &Options::default()).expect("formats");
    assert!(formatted.problems.is_empty());
    assert!(formatted.output.ends_with("html! { p {} }\n"));
}

/// Asserts that formatting `input` at `max_width` gives `expected` and that `expected` is
/// stable at that width.
fn assert_fmt_width(input: &str, max_width: usize, expected: &str) {
    assert_eq!(fmt_width(input, max_width), expected);
    assert_eq!(fmt_width(expected, max_width), expected);
}

#[test]
fn a_one_line_run_stays_on_one_line_in_an_expanded_block() {
    // The head wraps, so the body expands; the run stays together.
    assert_fmt(
        r#"html! {
    button.ghost type="button" data-on:click=(post(&BookReturn { id, shop: shop.id, from: requested.from })) { "Back to the «" (name) "»" }
}
"#,
        r#"html! {
    button.ghost
        type="button"
        data-on:click=(post(&BookReturn { id, shop: shop.id, from: requested.from }))
    {
        "Back to the «" (name) "»"
    }
}
"#,
    );
}

#[test]
fn an_authors_multi_line_run_stays_and_prevents_collapse() {
    let input = r#"html! {
    p {
        "Written by " (author)
        " on " (date)
    }
}
"#;
    assert_fmt(input, input);
    assert_fmt(
        "html! {\n    p {   \"a\"\n            (b) \"c\" }\n}\n",
        "html! {\n    p {\n        \"a\"\n        (b) \"c\"\n    }\n}\n",
    );
}

#[test]
fn a_one_line_run_on_its_own_line_still_collapses() {
    assert_fmt(
        "html! {\n    p {\n        \"Hello, \" (name) \"!\"\n    }\n}\n",
        "html! {\n    p { \"Hello, \" (name) \"!\" }\n}\n",
    );
}

#[test]
fn an_over_long_run_wraps_between_pieces_at_the_same_indent() {
    assert_fmt_width(
        r#"html! {
    p { "A very long line, " (name) " and some more text." }
}
"#,
        40,
        r#"html! {
    p {
        "A very long line, " (name)
        " and some more text."
    }
}
"#,
    );
    // A wrap is an author's break from then on: a larger width does not rejoin it.
    let wrapped = "html! {\n    p {\n        \"A very long line, \" (name)\n        \" and some more text.\"\n    }\n}\n";
    assert_eq!(fmt_width(wrapped, 120), wrapped);
    // Too long collapsed, fits expanded: the run stays on one line.
    assert_fmt_width(
        "html! {\n    p { \"Back to the «\" (name) \"»\" }\n}\n",
        34,
        "html! {\n    p {\n        \"Back to the «\" (name) \"»\"\n    }\n}\n",
    );
}

#[test]
fn a_piece_wider_than_the_line_overflows_on_its_own_line() {
    assert_fmt_width(
        r#"html! {
    p { (a) "a very long literal that does not fit" (b) }
}
"#,
        30,
        r#"html! {
    p {
        (a)
        "a very long literal that does not fit"
        (b)
    }
}
"#,
    );
}

#[test]
fn runs_end_at_elements_semicolons_comments_and_blank_lines() {
    assert_fmt(
        r#"html! {
    p {
        "Hello " (name) strong { "!" } " and " (count)
        "one" (name); "two"
        "three" (name) // comment
        "four" (name) /* block */ "five"

        "six" (name)
    }
}
"#,
        r#"html! {
    p {
        "Hello " (name)
        strong { "!" }
        " and " (count)
        "one" (name);
        "two"
        "three" (name) // comment
        "four" (name) /* block */
        "five"

        "six" (name)
    }
}
"#,
    );
}

#[test]
fn multi_line_pieces_end_a_run() {
    assert_fmt(
        "html! {\n    p {\n        \"a\" (e(\n            1)) \"b\nc\" (d) \"f\"\n    }\n}\n",
        "html! {\n    p {\n        \"a\"\n        (e(\n            1))\n        \"b\nc\"\n        (d) \"f\"\n    }\n}\n",
    );
}

#[test]
fn runs_at_the_top_level_and_in_attribute_values_and_control_flow() {
    assert_fmt_width(
        r#"html! {
    "Over " (name) " on the very top level."
    "Second " (name)
    a title={ "A book from " (name) "." } href="/" { "Browse" }
    @if done {
        "Completed by " (name)
        "."
    } @else {
        "Wanted by " (name) " since today, please do this"
    }
}
"#,
        40,
        r#"html! {
    "Over " (name)
    " on the very top level."
    "Second " (name)
    a
        title={
            "A book from " (name) "."
        }
        href="/"
    {
        "Browse"
    }
    @if done {
        "Completed by " (name)
        "."
    } @else {
        "Wanted by " (name)
        " since today, please do this"
    }
}
"#,
    );
    assert_fmt(
        "html! {\n    a title={ \"A book from \"\n        (name) } href=\"/\" {}\n}\n",
        "html! {\n    a\n        title={\n            \"A book from \"\n            (name)\n        }\n        href=\"/\" {}\n}\n",
    );
}

#[test]
fn backend_action_options_print_on_one_line_if_they_fit() {
    assert_fmt(
        "html! {\n    button data-on:click=js!{ @post( Save ,form=# edit,retry  =never ) } {}\n}\n",
        "html! {\n    button data-on:click=js!{ @post(Save, form = #edit, retry = never) } {}\n}\n",
    );
    assert_fmt(
        "html! {\n    p data-init=js!{ @get(Stock,form,retryInterval=1_000,openWhenHidden =$open) } {}\n}\n",
        "html! {\n    p data-init=js!{ @get(Stock, form, retryInterval = 1_000, openWhenHidden = $open) } {}\n}\n",
    );
    assert_fmt(
        "html! {\n    p data-init=js!{ @post(Save,payload={title:$title , \"a b\" :{ id:1, }, c:{ }},headers = {\"X-A\":x}) } {}\n}\n",
        "html! {\n    p\n        data-init=js!{\n            @post(\n                Save,\n                payload = { title: $title, \"a b\": { id: 1, }, c: {} },\n                headers = { \"X-A\": x }\n            )\n        } {}\n}\n",
    );
    // Too long: an argument per line, and in an object that is still too long a field per line.
    let input = r#"html! {
    button
        data-on:click=js!{
            @post(
                PublishWithNotification { id },
                payload = {
                    title: $title,
                    subtitle: $subtitle,
                    author: { first: $first_name, last: $last_name },
                    description: $description
                },
                headers = { "X-CSRF-Token": token }
            );
            $open = false
        } {}
}
"#;
    assert_fmt(input, input);
    let words: Vec<&str> = input.split_whitespace().collect();
    assert_fmt(&(words.join(" ") + "\n"), input);
    let input = r#"html! {
    button
        data-on:click=js!{
            @post(
                Save,
                payload = {
                    // nothing yet
                },
                form
            )
        } {}
}
"#;
    assert_fmt(input, input);
    let input = r#"html! {
    p
        data-init=js!{
            @get(
                Search,
                signals = [
                    // nothing yet
                ]
            )
        } {}
}
"#;
    assert_fmt(input, input);
    let input = r#"html! {
    p data-init=js!{ @get(Search, signals = [$q, $(page.signal())]) } {}
    p
        data-init=js!{
            @get(
                Search,
                signals = [
                    $search_text, // from the box
                    $selected_language,
                    $(filter.signal())
                ]
            )
        } {}
}
"#;
    assert_fmt(input, input);
    // Comments stay with their option or field, and a `//` comment breaks a short call too.
    assert_fmt(
        r#"html! {
    button data-on:click=js!{ @post(/* a */ PublishWithNotification { id: item.id, level }, /* b */ retry = never, payload = { title: $title, // c
        id: 1 /* d */ } /* e */) } {}
}
"#,
        r#"html! {
    button
        data-on:click=js!{
            @post( /* a */
                PublishWithNotification { id: item.id, level }, /* b */
                retry = never,
                payload = {
                    title: $title, // c
                    id: 1 /* d */
                } /* e */
            )
        } {}
}
"#,
    );
    // A comment between options stays where it is.
    let input = "html! {\n    button\n        data-on:click=js!{\n            @post(Save, /* that one */ form = #edit, retry = never)\n        } {}\n}\n";
    assert_fmt(input, input);
}

#[test]
fn a_hyphen_before_a_number_stays_glued_in_a_name() {
    let names = "html! {\n    p.-2px.mt--2 #row--1 data-x--2=\"a\" {}\n}\n";
    assert_fmt(names, names);
    assert_fmt(
        "html! {\n    p . - 2px . mt - - 2 # row -\n- 1 data-x- - 2=\"a\" {}\n}\n",
        names,
    );
    assert_fmt(
        "html! {\n    p.mt--   /* c */   2 {}\n}\n",
        "html! {\n    p.mt-- /* c */ 2 {}\n}\n",
    );
    assert_fmt(
        "html! {\n    p #row-- // c\n    1 {}\n}\n",
        "html! {\n    p #row-- // c\n        1 {}\n}\n",
    );
}

/// A string literal with a suffix is for the check pass, in `js!` as in `html!`.
#[test]
fn a_suffixed_string_in_js_is_formatted() {
    assert_fmt(
        "html! {\n    button   data-on:click=js!{ $a  =  \"a\"b ; @post(X,form=# \"x\"y) } {}\n}\n",
        "html! {\n    button data-on:click=js!{ $a = \"a\"b; @post(X, form = # \"x\"y) } {}\n}\n",
    );
    let file = "fn f() {\n    js!{ \"a\"b };\n}\n";
    assert_eq!(fmt(file), "fn f() {\n    js!{ \"a\"b };\n}\n");
}

#[test]
fn a_filter_that_does_not_fit_has_one_part_per_line() {
    assert_fmt(
        r#"html! {
    pre data-json-signals=js!{include=[$q,$(page.signal())],exclude="x"} {}
    pre data-json-signals=js!{ include = [$search_text, $selected_language, $current_page], exclude = r"^user\.(name|mail)$" } {}
    pre data-json-signals=js!{ include = [ // these
    $q ], exclude = [] } {}
}
"#,
        r#"html! {
    pre data-json-signals=js!{ include = [$q, $(page.signal())], exclude = "x" } {}
    pre
        data-json-signals=js!{
            include = [$search_text, $selected_language, $current_page],
            exclude = r"^user\.(name|mail)$"
        } {}
    pre
        data-json-signals=js!{
            include = [ // these
                $q
            ],
            exclude = []
        } {}
}
"#,
    );
}
