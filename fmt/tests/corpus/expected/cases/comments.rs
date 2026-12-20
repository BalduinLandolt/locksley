//! Comments in every position the formatter places them.

use locksley::{Html, html};

pub fn comments(name: &str, active: bool) -> Html {
    html! {
        // A comment before the first child.
        p { "a" } // trailing after a child
        /* block comment */
        p { "b" }

        // After a blank line.
        p {
            "c" // trailing inside a block
        }
        p {
            /* inline block comment */
            "d"
        }
        div.x // in a head
            .y
        {
            "e"
        }
        input
            type="checkbox" /* before an attribute */
            checked[active];
        span {
            ( /* inside parens */ name)
        }
        @if active /* before the block */ {
            "f"
        }
        ul {
            li { "g" }

            /* before the closing brace */
        }
        /*
         * A multi-line
         * block comment.
         */
        p { "h" }
        // Before the end.
    }
}

pub fn only_comment() -> Html {
    html! {
        /* nothing yet */
    }
}
