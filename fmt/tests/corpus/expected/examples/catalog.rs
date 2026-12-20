//! The catalogue: a shelf's books as a grid of cards, the sort bar, the empty state and
//! the pager.

use locksley::{Html, html, js};

use crate::routes::{AddToCart, ShelfPage, Wishlist};
use crate::views::{format, icons};
use crate::{Availability, Book, Shelf, Sort};

/// One shelf page: the heading, the sort bar and the grid.
pub fn shelf_page(shelf: &Shelf, books: &[Book], sort: Sort, page: u32, pages: u32) -> Html {
    html! {
        section.shelf aria-labelledby=#page-title {
            header.shelf-head {
                h1 #page-title.page-title tabindex="-1" { (shelf.name) }
                p.shelf-blurb { (shelf.blurb) }
                p.muted { (books.len()) " books on this page, " (shelf.book_count) " on the shelf" }
            }
            (sort_bar(shelf, sort))
            @if books.is_empty() {
                (empty_shelf(shelf))
            } @else {
                ul.grid role="list" {
                    @for book in books { li { (card(book)) } }
                }
            }
            (pager(shelf, sort, page, pages))
        }
    }
}

/// The card of a book in the grid.
pub fn card(book: &Book) -> Html {
    html! {
        article #book-(book.id).card.book-card
            aria-labelledby=#book-title-(book.id)
            aria-describedby=(#book-price-(book.id) #book-stock-(book.id))
        {
            a.cover-link href=(book.path()) tabindex="-1" aria-hidden="true" {
                img.cover src=(book.cover_url()) alt="" loading="lazy" width="160" height="240";
            }
            div.card-body {
                h3 #book-title-(book.id).card-title { a href=(book.path()) { (book.title) } }
                p.byline {
                    "by " (book.author)
                    @if let Some(translator) = &book.translator { ", translated by " (translator) }
                }
                p #book-price-(book.id).price { (format::price(book.price)) }
                p #book-stock-(book.id).stock { (availability(&book.availability)) }
                div.card-actions {
                    button.btn.btn-small
                        type="button"
                        disabled[!book.availability.can_order()]
                        data-on:click=js!{ @post(AddToCart { book: book.id }, signals = none) }
                    {
                        "Add to cart"
                    }
                    button.iconbtn
                        type="button"
                        aria-label="Keep for later"
                        aria-pressed=(book.wished)
                        data-on:click=js!{ @post(Wishlist { book: book.id }) }
                    {
                        (icons::star(16, book.wished))
                    }
                }
            }
        }
    }
}

/// The stock line: how soon the book can be had.
pub fn availability(availability: &Availability) -> Html {
    html! {
        @match availability {
            Availability::InStock(count) if *count > 5 => span.ok { "In stock" },
            Availability::InStock(count) => span.low { "Only " (count) " left" }
            Availability::Ordered { days } => { span.wait { "Ships in " (days) " days" } }
            Availability::Preorder(date) => span.wait { "Out on " (format::date(*date)) },
            Availability::OutOfPrint => "Out of print",
            Availability::Unknown => {}
        }
    }
}

fn sort_bar(shelf: &Shelf, sort: Sort) -> Html {
    html! {
        nav.sortbar aria-label="Sort" {
            span.muted { "Sort by" }
            @for option in Sort::ALL {
                @let current = option == sort;
                a.chip.chip-on[current]
                    href=(ShelfPage { shelf: shelf.id, sort: option, page: 1 }.path())
                    aria-current=[current.then_some("true")]
                {
                    (option.label())
                }
            }
        }
    }
}

fn empty_shelf(shelf: &Shelf) -> Html {
    html! {
        div.empty {
            (icons::lantern(40))
            p.empty-title { "Nothing on this shelf yet." }
            p.muted {
                "New books for "
                strong { (shelf.name) }
                " arrive most Thursdays. "
                a href="/new" { "See what came in this week" }
                "."
            }
        }
    }
}

/// Previous, the page numbers, next; the current page is not a link.
fn pager(shelf: &Shelf, sort: Sort, page: u32, pages: u32) -> Html {
    let link = |to: u32| {
        ShelfPage {
            shelf: shelf.id,
            sort,
            page: to,
        }
        .path()
    };
    html! {
        @if pages > 1 {
            nav.pager aria-label="Pages" {
                @if page > 1 { a.pager-prev rel="prev" href=(link(page - 1)) { "Previous" } }
                ol.pager-pages {
                    @for number in 1..=pages {
                        li {
                            @if number == page {
                                span.pager-current aria-current="page" { (number) }
                            } @else {
                                a href=(link(number)) { (number) }
                            }
                        }
                    }
                }
                @if page < pages { a.pager-next rel="next" href=(link(page + 1)) { "Next" } }
            }
        }
    }
}

/// The new arrivals strip on the home page: at most six covers in a row.
pub fn arrivals(books: &[Book]) -> Html {
    html! {
        section.arrivals aria-label="New arrivals" {
            h2.section-title { "New this week" }
            div.strip {
                @for book in books.iter().take(6) {
                    a.strip-item href=(book.path()) title={ (book.title) " by " (book.author) } {
                        img.strip-cover
                            src=(book.cover_url())
                            alt=(book.title)
                            width="96"
                            height="144";
                    }
                }
            }
        }
    }
}
