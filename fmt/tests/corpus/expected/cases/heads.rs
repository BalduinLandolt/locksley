//! Element heads: attached classes and ids, togglers, attribute values, wrapping.

use locksley::{Html, html};

pub fn heads(active: bool, title: Option<&str>, name: &str) -> Html {
    html! {
        a.btn.primary #save href="/save" { "Save" }
        .card #main { "nameless" }
        input.wide type="text" name=(name) checked[active] title=[title];
        li.tab.on[active] { "Tab" }
        span class={ "a " (name) " b" } {}
        p title="x" {}
        br;
        meta charset="utf-8";
        div
            data-on:click="x"
            data-bind:value="y"
            aria-label="A rather long text that fills up the line" {}
        button.btn.btn-large.btn-primary
            type="submit"
            form="checkout-form"
            aria-label="Save this order"
        {
            "Save"
        }
        input.field
            type="text"
            name="title"
            placeholder="Title of the new book"
            autocomplete="off"
            required;
        div.(name).(name) #(name) "data-x"="1" { "spliced names" }
        svg
            width="16"
            height="16"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="2"
        {
            path d="M6 6l12 12M18 6L6 18" {}
        }
        p.a-very-long-class-name-that-does-not-fit.another-very-long-class-name.and-one-more-class {
            "x"
        }
    }
}
