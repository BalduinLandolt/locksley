//! Text runs: adjacent string literals and splices keep the author's line breaks, stay
//! together on a line and wrap between pieces only where a line would overflow.

use locksley::{Html, html};

pub fn back(id: i64, name: &str) -> Html {
    html! {
        div {
            button.ghost.small
                type="button"
                data-on:click=(format!("@post('/books/{id}/return')"))
            {
                "Back to the «" (name) "»"
            }
        }
    }
}

pub fn kept(author: &str, date: &str) -> Html {
    html! {
        p {
            "Written by " (author)
            " on " (date)
        }
        p { "Hello, " (author) "!" }
        p {
            "Written by " (author) " on " (date) ", last changed by " (author) " on the " (date)
            ", late."
        }
    }
}

pub fn delimited(name: &str, count: usize) -> Html {
    html! {
        p {
            "Hello " (name)
            strong { "!" }
            " and " (count) " books"
            "one" (name);
            "two"
            "three" (name) // comment
            "four"

            "five" (name)
            "six
seven"
            (name)
        }
    }
}

pub fn contexts(name: &str, done: bool) -> Html {
    html! {
        a title={ "Book by " (name) } href="/" { "Open" }
        @if done {
            "Done by " (name)
            "."
        } @else {
            "Open for " (name) " since today, " (name) ", please finish it soon, thanks a lot"
        }
        "Top " (name) " on the very top level"
    }
}
