//! A book's page: cover, facts, the description, the buy box and the reviews.

use locksley::{Html, html, js};

use crate::routes::{AddToCart, NotifyMe};
use crate::views::{catalog, format, icons, reviews};
use crate::{Book, Customer, Edition, Review};

pub fn book_page(
    book: &Book,
    editions: &[Edition],
    reviews: &[Review],
    customer: Option<&Customer>,
) -> Html {
    html! {
        article.book-page aria-labelledby=#page-title {
            div.book-top {
                figure.book-cover {
                    img
                        src=(book.cover_url())
                        alt={ "Cover of " (book.title) }
                        width="320"
                        height="480";
                    @if let Some(credit) = &book.cover_credit {
                        figcaption.muted { "Cover: " (credit) }
                    }
                }
                div.book-facts {
                    h1 #page-title.page-title tabindex="-1" { (book.title) }
                    @if let Some(subtitle) = &book.subtitle { p.subtitle { (subtitle) } }
                    p.byline {
                        "by "
                        a href=(book.author_path()) { (book.author) }
                        @if let Some(translator) = &book.translator {
                            ", translated from the " (book.original_language) " by " (translator)
                        }
                    }
                    (facts(book))
                    (buy_box(book, customer))
                }
            }
            section.book-description aria-labelledby=#book-title-(book.id) {
                h2 #book-title-(book.id).section-title { "About the book" }
                @for paragraph in book.description.split("\n\n") { p { (paragraph) } }
            }
            @if editions.len() > 1 { (other_editions(book, editions)) }
            (reviews::section(book, reviews, customer))
        }
    }
}

/// The facts table: publisher, year, pages, language, format and ISBN.
fn facts(book: &Book) -> Html {
    html! {
        dl.facts {
            dt { "Publisher" }
            dd { (book.publisher) }
            dt { "Published" }
            dd { (book.year) }
            dt { "Pages" }
            dd { (book.pages) }
            dt { "Language" }
            dd { (book.language) }
            dt { "Format" }
            dd {
                (book.format.label())
                @if let Some(size) = book.dimensions {
                    ", " (size.width_mm) " x " (size.height_mm) " mm"
                }
            }
            dt { abbr title="International Standard Book Number" { "ISBN" } }
            dd.mono { (book.isbn) }
        }
    }
}

fn buy_box(book: &Book, customer: Option<&Customer>) -> Html {
    let can_order = book.availability.can_order();
    html! {
        div.buy-box.card aria-describedby=(#book-price-(book.id) #book-stock-(book.id)) {
            p #book-price-(book.id).price.price-large { (format::price(book.price)) }
            @if let Some(old) = book.list_price {
                p.muted {
                    "List price "
                    s { (format::price(old)) }
                    ", you save " (format::price(old - book.price)) "."
                }
            }
            p #book-stock-(book.id).stock { (catalog::availability(&book.availability)) }
            @if can_order {
                div.qty-row {
                    label.sr for=#line-(book.line_id())-quantity { "Quantity" }
                    input #line-(book.line_id())-quantity.qty
                        type="number"
                        min="1"
                        max="9"
                        value="1"
                        data-bind=$quantity;
                    button.btn.btn-primary.btn-wide // The main action of the page.
                        type="button"
                        data-indicator=$adding
                        data-attr:disabled=js!{ $adding || $quantity < 1 }
                        data-on:click=js!{ @post(AddToCart { book: book.id }, signals = all) }
                    {
                        span data-show=js!{ !$adding } { "Add to cart" }
                        span style="display:none" data-show=js!{ $adding } {
                            (icons::spinner(16)) " Adding"
                        }
                    }
                }
            } @else if let Some(customer) = customer {
                p.muted {
                    "We can let you know at "
                    strong { (customer.email) }
                    " when it is back."
                }
                button.btn.btn-ghost
                    type="button"
                    data-on:click=js!{ @post(NotifyMe { book: book.id }) }
                {
                    "Tell me when it is back"
                }
            } @else {
                p.muted {
                    a href="/sign-in" { "Sign in" }
                    " to be told when it is back."
                }
            }
            ul.perks {
                li { "Free delivery from " (format::price(crate::FREE_DELIVERY_FROM)) }
                li { "Gift wrap on request" }
                li {
                    "Collect in the shop, "
                    em { "usually" }
                    " the next day"
                }
            }
        }
    }
}

fn other_editions(book: &Book, editions: &[Edition]) -> Html {
    html! {
        section.editions aria-label="Other editions" {
            h2.section-title { "Other editions" }
            table.editions-table {
                thead {
                    tr {
                        th scope="col" { "Format" }
                        th scope="col" { "Year" }
                        th scope="col" { "Price" }
                        th {}
                    }
                }
                tbody {
                    @for edition in editions.iter().filter(|edition| edition.id != book.id) {
                        tr {
                            td { (edition.format.label()) }
                            td { (edition.year) }
                            td.num { (format::price(edition.price)) }
                            td {
                                a
                                    href=(edition.path())
                                    aria-label={ "Open the " (edition.format.label()) " edition" }
                                {
                                    "Open"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The quote block on a book page, when the publisher gave one.
pub fn quote(text: &str, source: &str) -> Html {
    html! {
        blockquote.quote {
            p { (text) }
            footer {
                "From "
                cite { (source) }
            }
        }
    }
}
