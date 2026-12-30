//! Id lists and the id-reference attributes: `attr=(#a #b)`, spliced items, `IdRefList`
//! values and the empty-list rule.

use locksley::{Html, Id, IdRefList, html, html_lazy};

mod id {
    locksley::ids! {
        title,
        subtitle,
        hint,
        col-title,
        menu,
        item-(u32),
    }
}

#[test]
fn id_ref_list_impls() {
    let a = Id::new("a");
    let b = Id::new("b");
    let array = [a, b];
    let vec = vec![a, b];
    let slice: &[Id] = &array;

    // Each impl named explicitly (method syntax would auto-deref to the owned impl).
    assert_eq!(<Id as IdRefList>::ids(&a), [a]);
    assert_eq!(<&Id as IdRefList>::ids(&&a), [a]);
    assert_eq!(<&&Id as IdRefList>::ids(&&&a), [a]);
    assert_eq!(<[Id; 2] as IdRefList>::ids(&array), [a, b]);
    assert_eq!(<&[Id; 2] as IdRefList>::ids(&&array), [a, b]);
    assert_eq!(<&[Id] as IdRefList>::ids(&slice), [a, b]);
    assert_eq!(<Vec<Id> as IdRefList>::ids(&vec), [a, b]);
    assert_eq!(<&Vec<Id> as IdRefList>::ids(&&vec), [a, b]);
    assert!(Vec::<Id>::new().ids().is_empty());
}

#[test]
fn static_lists() {
    const PAGE: Html = html! {
        section aria-labelledby=(#title #subtitle) { "x" }
        td headers=#col-title { "y" }
    };
    assert_eq!(
        PAGE.into_string(),
        concat!(
            r#"<section aria-labelledby="title subtitle">x</section>"#,
            r#"<td headers="col-title">y</td>"#,
        )
    );
}

#[test]
fn other_spellings_render_the_same() {
    mod class {
        pub(crate) const WIDE: &str = "wide";
    }
    let row = Id::new("row-7");
    let spelled = html! {
        p.(class::WIDE) #(id::TITLE) {}
        p id=(id::TITLE) class=(class::WIDE) {}
        p #(id::item__(7)) aria-labelledby=(#title #(id::item__(7))) {}
        p #(locksley::id!{item-(7)}) aria-labelledby=(#title #(id::HINT)) {}
        label for=(id::TITLE) {}
        label for=#(id::TITLE) {}
        label for=(#title) {}
        label for=(#(row)) {}
        label for=#(row) {}
        p aria-labelledby=(#title) aria-describedby=(#(row)) headers=#(row) {}
    };
    let literal = html! {
        p.wide #title {}
        p #title.wide {}
        p #item-(7) aria-labelledby=(#title #item-(7)) {}
        p #item-(7) aria-labelledby=(#title #hint) {}
        label for=#title {}
        label for=#title {}
        label for=#title {}
        label for=(row) {}
        label for=(row) {}
        p aria-labelledby=#title aria-describedby=(row) headers=(row) {}
    };
    // `id=(..)` renders where it stands.
    let spelled = spelled.into_string();
    assert_eq!(
        spelled.replace(
            r#"<p id="title" class="wide">"#,
            r#"<p class="wide" id="title">"#
        ),
        literal.into_string()
    );
}

#[test]
fn element_id_before_a_single_id_reference() {
    // `attr=#a` is exactly one id; an element id comes first (after the attribute it is a
    // compile error, `compile_fail/order-id-after-attribute.rs`).
    let row = Id::new("row-7");
    let result = html! {
        p #subtitle aria-labelledby=#title {}
        label #hint for=#title {}
        p #(row) aria-describedby=#hint {}
    };
    assert_eq!(
        result.into_string(),
        concat!(
            r#"<p id="subtitle" aria-labelledby="title"></p>"#,
            r#"<label id="hint" for="title"></label>"#,
            r#"<p id="row-7" aria-describedby="hint"></p>"#,
        )
    );
}

#[test]
fn quoted_and_spliced_items() {
    let row = format!("row-{}", 3);
    let row_error = Id::new(&row);
    let result = html! {
        p aria-describedby=(#hint #(row_error) # "legacy-note") {}
        p aria-labelledby=(#(row_error) #title) {}
        p aria-controls=(#(&row_error) #menu) {}
    };
    assert_eq!(
        result.into_string(),
        concat!(
            r#"<p aria-describedby="hint row-3 legacy-note"></p>"#,
            r#"<p aria-labelledby="row-3 title"></p>"#,
            r#"<p aria-controls="row-3 menu"></p>"#,
        )
    );
}

#[test]
fn every_id_ref_list_type() {
    let a = Id::new("a");
    let b = Id::new("b");
    let array = [a, b];
    let vec = vec![a, b];
    let result = html! {
        p aria-labelledby=(a) {}
        p aria-labelledby=(&a) {}
        p aria-labelledby=(&&a) {}
        p aria-labelledby=(array) {}
        p aria-labelledby=(&array) {}
        p aria-labelledby=(&array[..]) {}
        p aria-labelledby=(vec) {}
        p aria-labelledby=(&vec) {}
    };
    assert_eq!(
        result.into_string(),
        concat!(
            r#"<p aria-labelledby="a"></p>"#,
            r#"<p aria-labelledby="a"></p>"#,
            r#"<p aria-labelledby="a"></p>"#,
            r#"<p aria-labelledby="a b"></p>"#,
            r#"<p aria-labelledby="a b"></p>"#,
            r#"<p aria-labelledby="a b"></p>"#,
            r#"<p aria-labelledby="a b"></p>"#,
            r#"<p aria-labelledby="a b"></p>"#,
        )
    );
    // The value is not moved: `vec` is still usable.
    assert_eq!(vec.len(), 2);
}

#[test]
fn empty_lists_omit_the_attribute() {
    let empty: &[Id] = &[];
    let none: Vec<Id> = Vec::new();
    let result = html! {
        p aria-labelledby=(empty) title="t" {}
        p headers=(none) {}
        p headers=[Some(&none)] {}
    };
    assert_eq!(result.into_string(), r#"<p title="t"></p><p></p><p></p>"#);
}

#[test]
fn optional_lists() {
    let list = vec![id::TITLE, id::SUBTITLE];
    let some = Some(&list);
    let none: Option<Vec<Id>> = None;
    let one = Some(id::HINT);
    let result = html! {
        p aria-labelledby=[some] {}
        p aria-labelledby=[none] {}
        p aria-describedby=[one] {}
    };
    assert_eq!(
        result.into_string(),
        concat!(
            r#"<p aria-labelledby="title subtitle"></p>"#,
            r#"<p></p>"#,
            r#"<p aria-describedby="hint"></p>"#,
        )
    );
}

#[test]
fn optional_list_inside_macro_rules() {
    macro_rules! with_tt {
        ($o:tt) => {
            html! { p headers=[$o] {} }
        };
    }
    let some = Some([id::TITLE, id::HINT]);
    assert_eq!(
        with_tt!(some).into_string(),
        r#"<p headers="title hint"></p>"#
    );
}

#[test]
fn spliced_ids_are_escaped() {
    let odd = Id::new(r#"a"b&c"#);
    let list = [odd, Id::new("<d>")];
    let result = html! {
        p aria-labelledby=(#title #(odd)) {}
        p headers=(list) {}
    };
    assert_eq!(
        result.into_string(),
        concat!(
            r#"<p aria-labelledby="title a&quot;b&amp;c"></p>"#,
            r#"<p headers="a&quot;b&amp;c &lt;d&gt;"></p>"#,
        )
    );
}

#[test]
fn added_single_id_attributes() {
    let result = html! {
        button commandfor=#menu {}
        input aria-activedescendant=#hint aria-errormessage=#hint aria-details=#title;
    };
    assert_eq!(
        result.into_string(),
        concat!(
            r#"<button commandfor="menu"></button>"#,
            r#"<input aria-activedescendant="hint" aria-errormessage="hint" aria-details="title">"#,
        )
    );
}

#[test]
fn added_list_attributes_take_one_id_too() {
    let result = html! {
        div aria-owns=#menu {}
        td headers=#col-title {}
        div itemref=#hint {}
    };
    assert_eq!(
        result.into_string(),
        concat!(
            r#"<div aria-owns="menu"></div>"#,
            r#"<td headers="col-title"></td>"#,
            r#"<div itemref="hint"></div>"#,
        )
    );
}

#[test]
fn lazy_templates() {
    let ids = vec![id::TITLE, id::SUBTITLE];
    let extra = Id::new("extra");
    let lazy = html_lazy! {
        p aria-labelledby=(#(extra) #title) {}
        p aria-describedby=(ids) {}
    };
    let result = html! { (lazy) (lazy) };
    let once = concat!(
        r#"<p aria-labelledby="extra title"></p>"#,
        r#"<p aria-describedby="title subtitle"></p>"#,
    );
    assert_eq!(result.into_string(), format!("{once}{once}"));
}
