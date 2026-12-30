//! Checked classes and ids, quoted escape hatches and id-reference attributes.

use locksley::{Html, Id, IdRef, ToHtml, html, html_lazy};

/// The class constants as an app generates them; the templates below bring them into
/// scope with `use`, under the name `class`.
mod styles {
    pub(crate) const LIST_PANE: &str = "list-pane";
    pub(crate) const ACTIVE: &str = "active";
    pub(crate) const H2: &str = "h2";
    pub(crate) const A: &str = "a";
    pub(crate) const B: &str = "b";
    pub(crate) const C: &str = "c";
    pub(crate) const X: &str = "x";
    pub(crate) const CARD_TITLE: &str = "card-title";
    pub(crate) const CARD__TITLE: &str = "card--title";
    pub(crate) const CARD·TITLE: &str = "card_title";
    pub(crate) const CARD··TITLE: &str = "card__title";
    pub(crate) const CARD··TITLE__ACTIVE: &str = "card__title--active";
    pub(crate) const COL·2: &str = "col_2";
}

mod id {
    locksley::ids! {
        /// The page heading.
        page-title,
        new-title,
        menu,
        note,
        main_nav,
    }
}

use styles as class;

#[test]
fn literal_and_toggled_classes() {
    let active = true;
    let result = html! { div.list-pane.h2.active[active] {} };
    assert_eq!(
        result.into_string(),
        r#"<div class="list-pane h2 active"></div>"#
    );
    let active = false;
    let result = html! { div.list-pane.active[active] {} };
    assert_eq!(result.into_string(), r#"<div class="list-pane"></div>"#);
}

#[test]
fn names_with_underscores() {
    let active = true;
    let result = html! {
        p.card-title.card--title.card_title.card__title.col_2.card__title--active[active] {}
    };
    assert_eq!(
        result.into_string(),
        r#"<p class="card-title card--title card_title card__title col_2 card__title--active"></p>"#
    );
    assert_eq!(id::MAIN·NAV.to_string(), "main_nav");
    let result =
        html! { nav #main_nav aria-labelledby=(#menu #main_nav) {} label for=#main_nav {} };
    assert_eq!(
        result.into_string(),
        concat!(
            r#"<nav id="main_nav" aria-labelledby="menu main_nav"></nav>"#,
            r#"<label for="main_nav"></label>"#,
        )
    );
}

#[test]
fn toggled_and_static_classes_mix_without_stray_spaces() {
    fn render(a: bool, b: bool, c: bool) -> String {
        html! { p.a[a].x {} p.a[a].b[b].x {} p.a[a].b[b] {} p.a[a].b[b].c[c] {} }.into_string()
    }
    assert_eq!(
        render(true, true, true),
        concat!(
            r#"<p class="x a"></p>"#,
            r#"<p class="x a b"></p>"#,
            r#"<p class="a b"></p>"#,
            r#"<p class="a b c"></p>"#,
        )
    );
    assert_eq!(
        render(false, true, false),
        concat!(
            r#"<p class="x"></p>"#,
            r#"<p class="x b"></p>"#,
            r#"<p class="b"></p>"#,
            r#"<p class="b"></p>"#,
        )
    );
    assert_eq!(
        render(false, false, true),
        concat!(
            r#"<p class="x"></p>"#,
            r#"<p class="x"></p>"#,
            r#"<p class=""></p>"#,
            r#"<p class="c"></p>"#,
        )
    );
    assert_eq!(
        render(true, false, true),
        concat!(
            r#"<p class="x a"></p>"#,
            r#"<p class="x a"></p>"#,
            r#"<p class="a"></p>"#,
            r#"<p class="a c"></p>"#,
        )
    );
}

#[test]
fn optional_id_reference_inside_macro_rules() {
    macro_rules! with_ident {
        ($o:ident) => {
            html! { label for=[$o] {} }
        };
    }
    macro_rules! with_tt {
        ($o:tt) => {
            html! { label for=[$o] {} }
        };
    }
    let note = Some(id::NOTE);
    assert_eq!(
        with_ident!(note).into_string(),
        r#"<label for="note"></label>"#
    );
    assert_eq!(
        with_tt!(note).into_string(),
        r#"<label for="note"></label>"#
    );
    let none: Option<Id> = None;
    assert_eq!(with_tt!(none).into_string(), "<label></label>");
}

#[test]
fn static_template_with_checked_names_is_const() {
    const PAGE: Html = html! { h1 #page-title.list-pane { "Tasks" } };
    assert_eq!(
        PAGE.into_string(),
        r#"<h1 class="list-pane" id="page-title">Tasks</h1>"#
    );
}

#[test]
fn quoted_names_are_unchecked() {
    let result = html! { p."md:flex"."Foo_bar" # "Not-Declared" {} };
    assert_eq!(
        result.into_string(),
        r#"<p class="md:flex Foo_bar" id="Not-Declared"></p>"#
    );
}

#[test]
fn spliced_classes_and_ids() {
    // `#(id::MENU)` would be an error (write `#menu`); a local is a dynamic value.
    let dynamic = "dyn";
    let menu = id::MENU;
    let result = html! { p.(dynamic) #(menu) {} };
    assert_eq!(result.into_string(), r#"<p class="dyn" id="menu"></p>"#);
}

#[test]
fn id_reference_forms() {
    let declared = id::NEW_TITLE;
    let row = format!("task-{}", 7);
    let some = Some(id::NOTE);
    let none: Option<Id> = None;
    let result = html! {
        label for=#new-title {}
        label for=# "free-form" {}
        button aria-controls=(declared) {}
        button aria-controls=(&declared) {}
        p aria-describedby=[some] {}
        p aria-describedby=[none] {}
        li aria-labelledby=(Id::new(&row)) {}
        output "for"="anything" {}
    };
    assert_eq!(
        result.into_string(),
        concat!(
            r#"<label for="new-title"></label>"#,
            r#"<label for="free-form"></label>"#,
            r#"<button aria-controls="new-title"></button>"#,
            r#"<button aria-controls="new-title"></button>"#,
            r#"<p aria-describedby="note"></p>"#,
            r#"<p></p>"#,
            r#"<li aria-labelledby="task-7"></li>"#,
            r#"<output for="anything"></output>"#,
        )
    );
}

#[test]
fn quoted_attribute_names_are_unchecked() {
    let result = html! { p "id"="free" "class"="a b" {} };
    assert_eq!(result.into_string(), r#"<p id="free" class="a b"></p>"#);
}

#[test]
fn dynamic_id_and_class_attributes() {
    let value = "computed";
    let result = html! { p id=(value) class=(value) {} };
    assert_eq!(
        result.into_string(),
        r#"<p id="computed" class="computed"></p>"#
    );
}

#[test]
fn lazy_template() {
    let lazy = html_lazy! { p.list-pane #menu aria-controls=#note {} };
    assert_eq!(
        html! { (lazy) }.into_string(),
        r#"<p class="list-pane" id="menu" aria-controls="note"></p>"#
    );
}

#[test]
fn class_module_in_a_function() {
    mod local {
        pub(crate) const LIST_PANE: &str = "list-pane";
    }
    use local as class;
    let result = html! { p.list-pane {} };
    assert_eq!(result.into_string(), r#"<p class="list-pane"></p>"#);
}

#[test]
fn id_type() {
    const DECLARED: Id<'static> = Id::new("page-title");
    assert_eq!(DECLARED, id::PAGE_TITLE);
    assert_eq!(DECLARED.to_string(), "page-title");
    assert_eq!(Id::new("a<b&c").to_html().into_string(), "a&lt;b&amp;c");
    fn takes_id_ref(value: impl IdRef) -> String {
        value.to_html().into_string()
    }
    let by_ref: &Id = &DECLARED;
    let by_ref_ref: &&Id = &by_ref;
    assert_eq!(takes_id_ref(DECLARED), "page-title");
    assert_eq!(takes_id_ref(by_ref), "page-title");
    assert_eq!(takes_id_ref(by_ref_ref), "page-title");
}

#[test]
#[should_panic(expected = "an id must not be empty")]
fn empty_id_panics() {
    let empty = String::new();
    let _ = Id::new(&empty);
}

#[test]
#[should_panic(expected = "an id must not contain whitespace")]
fn id_with_whitespace_panics() {
    let spaced = String::from("a b");
    let _ = Id::new(&spaced);
}
