//! Id families: `#item-(id)` in an element id, a single reference, a list and `js!`,
//! with spaces around the `-`, comments inside, and in wrapped heads. The parts and holes
//! print glued; the hole expressions stay verbatim.

use locksley::{Html, html};

pub fn families(item: i64, card: i64, level: &'static str) -> Html {
    html! {
        div #item-(item).line { "x" }
        a #card-(card)-access.ttl href="/" { "Open" }
        label for=#row-link-(item) { "Row" }
        p aria-describedby=(#hint #price-desc-(level)) { "y" }
        button #row-(level)-(item) data-on:click=js!{ @focusId(#card-(card)-access) } { "z" }
        button #row-(level)-(item)
            type="button"
            data-on:click=js!{ if $pop == #row-(level)-(item) { @focusId(#card-(card)-access) } }
            data-attr:aria-expanded=js!{ $pop == #row-(level)-(item) }
        {
            "wrapped"
        }
        section
            aria-labelledby=(
                #a-really-long-section-heading-name
                #row-(level)-(item)
                #card-(card)-access
                #checkout-error-message
            )
        {
            "list"
        }
        div #a-(1)-(2)-(3)-(4) {}
        div /* before */ #item /* in */ -(item) /* after */
        {
            "c"
        }
    }
}
