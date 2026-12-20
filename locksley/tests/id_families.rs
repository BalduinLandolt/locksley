//! Id families: `task-(i64)` declared with `ids!`, written in templates and with
//! `id!`. Rendering in every place, the part types, escaping, `Eq` and `Hash` by text, and
//! the forms of `#(expr)` that stay permissive. `js!` is in `js.rs`.

use std::{
    collections::HashSet,
    hash::{Hash, Hasher},
};

use locksley::{Id, ToHtml, html, html_lazy, id};

mod id {
    locksley::ids! {
        page-title,
        /// A task row.
        task-(i64),
        row-link-(i64),
        user-(i64)-access,
        row-(&'static str)-(i64),
        key-(&'static str),
        pair-(u8)-(u16)-(u32)-(u64),
        sizes-(usize)-(isize)-(i8)-(i16),
        wide-(u64),
        signed-(i64),
        small-(i32),
        type-(u8),
    }
}

#[test]
fn an_element_id() {
    let task = 7;
    let result = html! {
        div #task-(task) { "x" }
        p #task-(task + 1) { "y" }
    };
    assert_eq!(
        result.into_string(),
        r#"<div id="task-7">x</div><p id="task-8">y</p>"#
    );
}

#[test]
fn holes_in_the_middle_and_several_holes() {
    let user = 12;
    let result = html! {
        button #user-(user)-access { "Deactivate" }
        button #row-("priority")-(40) { "Priority" }
        i #pair-(1)-(2)-(3)-(4) {}
    };
    assert_eq!(
        result.into_string(),
        concat!(
            r#"<button id="user-12-access">Deactivate</button>"#,
            r#"<button id="row-priority-40">Priority</button>"#,
            r#"<i id="pair-1-2-3-4"></i>"#,
        )
    );
}

#[test]
fn a_family_in_id_references() {
    let (a, b) = (3, 4);
    let result = html! {
        label for=#row-link-(a) { "Row" }
        button popovertarget=#user-(b)-access {}
        p aria-describedby=(#page-title #row-link-(a) #task-(b)) {}
        p aria-controls=#task-(a) {}
        div #page-title {}
    };
    assert_eq!(
        result.into_string(),
        concat!(
            r#"<label for="row-link-3">Row</label>"#,
            r#"<button popovertarget="user-4-access"></button>"#,
            r#"<p aria-describedby="page-title row-link-3 task-4"></p>"#,
            r#"<p aria-controls="task-3"></p>"#,
            r#"<div id="page-title"></div>"#,
        )
    );
}

#[test]
fn a_family_in_html_lazy() {
    let task = 5;
    let lazy = html_lazy! { li #task-(task) { "five" } };
    assert_eq!(
        html! { ul { (lazy) } }.into_string(),
        r#"<ul><li id="task-5">five</li></ul>"#
    );
}

#[test]
fn the_id_macro_makes_an_id() {
    fn describe(id: Id<'_>) -> String {
        id.to_string()
    }
    let row = 12;
    let trigger = id! {row - link - (row)};
    // `Id` is `Copy`.
    let again = trigger;
    assert_eq!(describe(trigger), "row-link-12");
    assert_eq!(describe(again), "row-link-12");
    assert_eq!(id! {user - (row) - access}.to_string(), "user-12-access");
    let markup = html! { a #(trigger) href="#" { "x" } button aria-controls=(trigger) {} };
    assert_eq!(
        markup.into_string(),
        r##"<a id="row-link-12" href="#">x</a><button aria-controls="row-link-12"></button>"##
    );
}

#[test]
fn integer_parts_are_decimal_up_to_the_limits() {
    assert_eq!(
        id! {signed - (i64::MIN)}.to_string(),
        "signed--9223372036854775808"
    );
    assert_eq!(
        id! {signed - (i64::MAX)}.to_string(),
        "signed-9223372036854775807"
    );
    assert_eq!(id! {signed - (0)}.to_string(), "signed-0");
    assert_eq!(id! {signed - (-1)}.to_string(), "signed--1");
    assert_eq!(
        id! {wide - (u64::MAX)}.to_string(),
        "wide-18446744073709551615"
    );
    assert_eq!(id! {wide - (0)}.to_string(), "wide-0");
    assert_eq!(id! {small - (i32::MIN)}.to_string(), "small--2147483648");
    assert_eq!(
        id! {pair - (u8::MAX) - (u16::MAX) - (u32::MAX) - (u64::MAX)}.to_string(),
        "pair-255-65535-4294967295-18446744073709551615"
    );
    assert_eq!(
        id! {sizes - (usize::MAX) - (isize::MIN) - (i8::MIN) - (i16::MAX)}.to_string(),
        format!("sizes-{}-{}--128-32767", usize::MAX, isize::MIN)
    );
}

#[test]
fn a_keyword_is_a_fine_fragment() {
    assert_eq!(id! {type-(3)}.to_string(), "type-3");
    assert_eq!(
        html! { p #type-(3) {} }.into_string(),
        r#"<p id="type-3"></p>"#
    );
}

#[test]
fn keys_are_text_and_are_escaped() {
    const KEY: &str = "menu";
    assert_eq!(id! {key - (KEY)}.to_string(), "key-menu");
    let result = html! { p #key-("a\"b<c&d") {} label for=#key-("x>y") {} };
    assert_eq!(
        result.into_string(),
        r#"<p id="key-a&quot;b&lt;c&amp;d"></p><label for="key-x&gt;y"></label>"#
    );
    assert_eq!(id! {key - ("a\"b")}.to_html().into_string(), "key-a&quot;b");
}

#[test]
#[should_panic(expected = "an id family key must not be empty")]
fn an_empty_key_panics() {
    let _ = id! {key - ("")};
}

#[test]
#[should_panic(expected = "an id family key must not contain whitespace")]
fn a_key_with_whitespace_panics() {
    let _ = id! {key - ("a b")};
}

#[test]
#[should_panic(expected = "an id family key must not contain whitespace")]
fn a_key_with_a_newline_panics() {
    let _ = html! { p #key-("a\nb") {} };
}

#[test]
fn display_and_debug_write_the_text() {
    let id = id! {row - ("priority") - (40)};
    assert_eq!(id.to_string(), "row-priority-40");
    assert_eq!(format!("{id}"), "row-priority-40");
    assert_eq!(format!("{id:?}"), r#"Id("row-priority-40")"#);
    assert_eq!(format!("{:?}", Id::new("a")), r#"Id("a")"#);
    assert_eq!(format!("{:>20}", id.to_string()), "     row-priority-40");
}

#[test]
fn equality_and_hash_follow_the_written_text() {
    assert_eq!(id! {task - (7)}, Id::new("task-7"));
    assert_eq!(Id::new("task-7"), id! {task - (7)});
    assert_ne!(id! {task - (7)}, Id::new("task-8"));
    assert_ne!(id! {task - (7)}, id! {task - (8)});
    assert_ne!(id! {task - (7)}, Id::new("task-70"));
    assert_ne!(id! {task - (7)}, Id::new("task-"));
    assert_eq!(id! {task - (-7)}, Id::new("task--7"));
    // Different families that write the same text are the same id.
    assert_eq!(id! {row - ("link") - (7)}, id! {row - link - (7)});
    assert_eq!(id! {row - ("a-b") - (1)}, Id::new("row-a-b-1"));

    let mut set: HashSet<Id<'_>> = HashSet::new();
    set.insert(id! {task - (7)});
    set.insert(Id::new("task-7"));
    set.insert(id! {row - ("link") - (7)});
    set.insert(id! {row - link - (7)});
    set.insert(id::PAGE_TITLE);
    assert_eq!(set.len(), 3);
    assert!(set.contains(&Id::new("row-link-7")));
}

/// A hasher that keeps what it is fed, to see that a fixed id and a family member that write
/// the same text feed it the same bytes whatever their pieces.
#[derive(Default)]
struct Recording(Vec<u8>);

impl Hasher for Recording {
    fn finish(&self) -> u64 {
        0
    }

    fn write(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }
}

#[test]
fn hash_feeds_the_same_bytes_for_the_same_text() {
    fn recorded(id: Id<'_>) -> Vec<u8> {
        let mut hasher = Recording::default();
        id.hash(&mut hasher);
        hasher.0
    }
    assert_eq!(recorded(id! {task - (7)}), recorded(Id::new("task-7")));
    assert_eq!(
        recorded(id! {user - (12) - access}),
        recorded(Id::new("user-12-access"))
    );
    assert_eq!(
        recorded(id! {row - ("a") - (1)}),
        recorded(Id::new("row-a-1"))
    );
    assert_eq!(recorded(Id::new("ab")).last(), Some(&0xff));

    // A hasher that is sensitive to how the bytes are chunked.
    #[derive(Default)]
    struct Chunky(u64);
    impl Hasher for Chunky {
        fn finish(&self) -> u64 {
            self.0
        }
        fn write(&mut self, bytes: &[u8]) {
            self.0 = self
                .0
                .wrapping_mul(31)
                .wrapping_add(bytes.len() as u64 * 7 + u64::from(bytes[0]));
        }
    }
    let hashed = |id: Id<'_>| {
        let mut hasher = Chunky::default();
        id.hash(&mut hasher);
        hasher.finish()
    };
    assert_eq!(hashed(id! {task - (7)}), hashed(Id::new("task-7")));
    assert_eq!(
        hashed(id! {user - (12) - access}),
        hashed(Id::new("user-12-access"))
    );
}

#[test]
fn display_is_the_text_of_fixed_ids() {
    assert_eq!(id::PAGE_TITLE.to_string(), "page-title");
    assert_eq!(Id::new("x").to_string(), "x");
}

// `#(expr)` stays permissive: an `Id` or any string, unless the feature `strict-values`
// is on (then only an `Id`, see `splices_take_only_ids_with_strict_values`).

#[cfg(not(feature = "strict-values"))]
#[test]
fn splices_still_take_ids_and_strings() {
    let owned = String::from("a<b");
    let computed = Id::new(&owned);
    let family = id! {task - (1)};
    let result = html! {
        div #(family) {}
        div #(computed) {}
        div #(&owned) {}
        div #(owned.as_str()) {}
        div #("lit") {}
        div #{ "a" (1) } {}
    };
    assert_eq!(
        result.into_string(),
        concat!(
            r#"<div id="task-1"></div>"#,
            r#"<div id="a&lt;b"></div>"#,
            r#"<div id="a&lt;b"></div>"#,
            r#"<div id="a&lt;b"></div>"#,
            r#"<div id="lit"></div>"#,
            r#"<div id="a1"></div>"#,
        )
    );
}

#[cfg(feature = "strict-values")]
#[test]
fn splices_take_only_ids_with_strict_values() {
    let owned = String::from("a<b");
    let computed = Id::new(&owned);
    let family = id! {task - (1)};
    let result = html! {
        div #(family) {}
        div #(&family) {}
        div #(computed) {}
        div #(Id::new("lit")) {}
    };
    assert_eq!(
        result.into_string(),
        concat!(
            r#"<div id="task-1"></div>"#,
            r#"<div id="task-1"></div>"#,
            r#"<div id="a&lt;b"></div>"#,
            r#"<div id="lit"></div>"#,
        )
    );
}

#[test]
fn quoted_ids_are_unchanged() {
    let result = html! { p # "free id?" {} label for=# "x-1" {} };
    assert_eq!(
        result.into_string(),
        r#"<p id="free id?"></p><label for="x-1"></label>"#
    );
}

/// `Id` is `Copy` and holds up to four parts inline: a size change shows here.
#[test]
fn id_size_is_pinned() {
    assert_eq!(std::mem::size_of::<Id<'static>>(), 112);
}
