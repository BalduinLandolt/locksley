//! The search box in the top bar and its results list. Typing searches after a pause;
//! the arrow keys move through the results, Enter opens one.

use locksley::{Html, html, js};

use crate::routes::{Search, SearchPage};
use crate::views::{format, icons};
use crate::{Hit, HitKind};

const POP_SEARCH: &str = "search";

pub fn search_box() -> Html {
    let clear = js! { $query = ""; $pop = ""; @focusId(#search-input) };
    html! {
        div.search role="search" {
            label.sr for=#search-input { "Search the shop" }
            input #search-input.search-input
                type="search"
                placeholder="Title, author or ISBN"
                autocomplete="off"
                aria-controls=#search-results
                aria-describedby=#search-hint
                data-bind=$query
                data-on:input__debounce.300ms.leading=js!{
                    if $query.trim() != "" {
                        $pop = POP_SEARCH;
                        @get(Search, signals = all)
                    } else {
                        $pop = ""
                    }
                }
                data-on:keydown=js!{
                    // Down moves into the results, Escape clears.
                    if evt.key == "ArrowDown" { evt.preventDefault(); @focusFirst(#search-results) }
                    if evt.key == "Escape" { clear }
                };
            p #search-hint.sr { "Results appear as you type." }
            button.iconbtn.search-clear
                type="button"
                aria-label="Clear the search"
                style="display:none"
                data-show=js!{ $query != "" }
                data-on:click=(clear)
            {
                (icons::close(14))
            }
            div #search-results.search-pop
                role="listbox"
                aria-label="Results"
                style="display:none"
                data-show=js!{ $pop == POP_SEARCH } {}
        }
    }
}

/// The results for the pop-up, grouped by kind.
pub fn results(query: &str, hits: &[Hit]) -> Html {
    html! {
        div #search-results.search-pop
            role="listbox"
            aria-label="Results"
            data-show=js!{ $pop == POP_SEARCH }
        {
            @if hits.is_empty() {
                p.search-none { "Nothing found for \u{201c}" (query) "\u{201d}." }
            }
            @for kind in [HitKind::Book, HitKind::Author, HitKind::Shelf] {
                @let group: Vec<&Hit> = hits
                    .iter()
                    .filter(|hit| hit.kind == kind)
                    .collect();
                @if !group.is_empty() {
                    p.search-group { (kind.label()) }
                    @for hit in group { (result(hit)) }
                }
            }
            a.search-all href=(SearchPage { query: query.to_owned(), page: 1 }.path()) {
                "All results for "
                strong { (query) }
            }
        }
    }
}

fn result(hit: &Hit) -> Html {
    html! {
        a.search-hit
            role="option"
            href=(hit.path)
            data-on:keydown=js!{
                if evt.key == "ArrowDown" {
                    @focusNext(#search-results)
                } else if evt.key == "ArrowUp" { @focusPrevious(#search-input) }
            }
        {
            @match hit.kind {
                HitKind::Book => (icons::lantern(14)),
                HitKind::Author => (icons::user(14)),
                HitKind::Shelf => (icons::info(14))
            }
            span.grow { (hit.title) }
            @if let Some(detail) = &hit.detail { span.muted { (detail) } }
        }
    }
}

/// The full results page, with a count and the pager.
pub fn search_page(query: &str, hits: &[Hit], total: usize) -> Html {
    html! {
        h1 #page-title.page-title tabindex="-1" { "Search" }
        p.muted {
            (total) " results for "
            strong { "\u{201c}" (query) "\u{201d}" }
            @if total > hits.len() { ", showing the first " (hits.len()) }
        }
        ol.search-list {
            @for (index, hit) in hits.iter().enumerate() {
                li value=(index + 1) {
                    a href=(hit.path) { (hit.title) }
                    " "
                    span.muted { (format::kind(hit.kind)) }
                }
            }
        }
    }
}

/// While typing: the spinner shows after a short pause, not at once.
pub fn pending() -> Html {
    html! {
        span.search-spinner
            style="display:none"
            data-show=js!{ $searching && $query.trim() != "" && !$offline }
        {
            (icons::spinner(14))
        }
    }
}

/// The empty search page.
pub fn hint() -> Html {
    html! { p.muted { "Try a title, an author or an ISBN." } }
}
