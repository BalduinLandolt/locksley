#![allow(dead_code)]

mod action {
    locksley::js_stubs! {
        "../js_actions/menu.js":
        // Unknown kinds.
        fn menuLeft(x: Number) -> String;
        // A Datastar action's name.
        fn post();
        // Rust keywords as the name, also raw and reserved in edition 2024.
        fn type();
        fn r#type();
        fn gen();
        // Not a name.
        fn _();
        // Not ASCII.
        fn café();
        // An attribute other than a doc comment.
        #[expect(dead_code)]
        fn focus();
        // Not a stub line.
        const anchorLeft: Num;
        // Lines that end early, an empty line, a doc comment with no line.
        fn early() -> ;
        fn early;
        ;
        /// The end.
        ;
        // No `;`.
        fn anchorLeft() -> Num
    }
}

mod no_path {
    locksley::js_stubs! {
        fn menuLeft(x: Num) -> Str;
    }
}

fn main() {}
