//! Checked ids and id references: `attr=#name` stays glued, in short and wrapped
//! heads. Id lists (in parentheses): one space between items, on the
//! attribute's line in a flat head, broken inside the parentheses (one item per line)
//! when a wrapped head's list does not fit. The element's id comes before the attributes
//! `p #b attr=#a`.

use locksley::{Html, html};

pub fn ids(note: Option<locksley::Id<'_>>, x: &str, row_error: locksley::Id<'_>) -> Html {
    html! {
        label for=#new-title { "Title" }
        input #new-title.input.ghostinput[true] type="text" list=#options;
        label for=# "free" { "Free" }
        button.btn.btn-large.btn-primary
            type="button"
            aria-controls=#checkout-menu
            popovertarget=#checkout-menu
        {
            "Menu"
        }
        p aria-describedby=[note] aria-labelledby=#page-title { "x" }
        td.cell headers=(#col-title #row-3) { (x) }
        div.panel.panel-wide.panel-muted
            role="region"
            aria-labelledby=(
                #checkout-heading
                #checkout-subheading
                #checkout-help-text
                #checkout-error-message
            )
        {
            "x"
        }
        p aria-describedby=(#hint #(row_error) # "legacy-note") { "y" }
        section
            aria-labelledby=(
                #a-really-long-section-heading-name
                #(row_error)
                # "an-unchecked-legacy-heading"
            )
        {
            "z"
        }
        p
            aria-labelledby=(
                #a /* then */
                #b
            )
        {
            "z"
        }
        p #intro aria-labelledby=#page-title { "w" }
        p aria-labelledby=(#page-title #intro) { "v" }
    }
}
