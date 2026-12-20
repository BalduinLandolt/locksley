//! The page shell: the document head, the top bar with the search box and the cart
//! button, the shelf navigation and the footer.

use locksley::{Html, html, js};

use crate::routes::{CartPanel, SignOut};
use crate::views::{icons, search};
use crate::{Customer, Shelf};

pub struct Page<'a> {
    pub title: &'a str,
    pub description: Option<&'a str>,
    pub cart_count: usize,
    pub customer: Option<&'a Customer>,
    pub shelves: &'a [Shelf],
    pub current: Option<ShelfId>,
}

/// The whole document around `body`.
pub fn page(page: &Page<'_>, body: Html) -> Html {
    html! {
        (locksley::DOCTYPE)
        html lang="en" {
            head {
                meta charset="utf-8";
                meta
                    name="viewport"
                    content="width=device-width, initial-scale=1, viewport-fit=cover";
                base href="https://paper-lantern.example/";
                title { (page.title) " | Paper Lantern Books" }
                @if let Some(description) = page.description {
                    meta name="description" content=(description);
                }
                link rel="stylesheet" href="/static/shop.css";
                link
                    rel="preload"
                    href="/static/fonts/literata-regular.woff2"
                    as="font"
                    type="font/woff2"
                    crossorigin;
                script type="module" src="/static/datastar.js" {}
            }
            body.shop data-signals:cart_open="false" data-signals:pop="''" {
                (top_bar(page))
                div.columns {
                    (shelf_nav(page.shelves, page.current))
                    main #content.content tabindex="-1" { (body) }
                }
                (footer())
                div #toast.toasts aria-live="polite" {}
                div #effects {}
            }
        }
    }
}

fn top_bar(page: &Page<'_>) -> Html {
    html! {
        header.topbar {
            a.brand href="/" aria-label="Paper Lantern Books, home" {
                (icons::lantern(22))
                span.brand-name { "Paper Lantern" }
            }
            (search::search_box())
            nav.account aria-label="Account" {
                @match page.customer {
                    Some(customer) => {
                        a.account-link href="/account" {
                            (icons::user(16))
                            span.hide-narrow { (customer.first_name) }
                        }
                        form.inline method="post" action=(SignOut.path()) {
                            button.linkbtn type="submit" { "Sign out" }
                        }
                    }
                    None => a.account-link href="/sign-in" { "Sign in" },
                }
            }
            button #cart-button.iconbtn.cart-button
                type="button"
                aria-controls=#cart-panel
                aria-expanded="false"
                data-attr:aria-expanded=js!{ $cart_open }
                data-on:click=js!{
                    $cart_open = !$cart_open;
                    if $cart_open { @get(CartPanel, signals = none) }
                }
            {
                (icons::bag(18))
                @if page.cart_count > 0 { span.badge { (page.cart_count) } }
                span.sr { "Cart" }
            }
        }
    }
}

/// The shelves on the left; the current one is marked.
fn shelf_nav(shelves: &[Shelf], current: Option<ShelfId>) -> Html {
    html! {
        nav.shelves aria-label="Shelves" {
            h2.nav-head { "Shelves" }
            ul.nav-list {
                @for shelf in shelves {
                    @let is_current = current == Some(shelf.id);
                    li {
                        a.nav-link.current[is_current]
                            href=(shelf.path())
                            aria-current=[is_current.then_some("page")]
                        {
                            span.nav-dot style=(format!("--dot: var(--shelf-{})", shelf.colour)) {}
                            span.grow { (shelf.name) }
                            span.count { (shelf.book_count) }
                        }
                    }
                }
            }
        }
    }
}

fn footer() -> Html {
    html! {
        footer.footer {
            p { "Paper Lantern Books, 4 Quill Lane. Open Tuesday to Saturday, " "10 to 18." }
            p.small {
                "Prices include VAT. "
                a href="/returns" { "Returns" }
                " and "
                a href="/privacy" { "privacy" }
                "."
            }
        }
    }
}

/// A one-line template keeps its shape.
pub fn skip_link() -> Html {
    html! { a.skip href="#content" { "Skip to the books" } }
}

/// Built by a closure and passed on.
pub fn notice(text: &str, tone: Tone) -> Html {
    let class = match tone {
        Tone::Info => "notice-info",
        Tone::Warning => "notice-warning",
    };
    let body = |text: &str| html! { p.notice-text { (text) } };
    html! { div.notice.(class) role="status" { (icons::info(16)) (body(text)) } }
}
