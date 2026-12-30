//! The templates, and the names that they are checked against.

use locksley::{DOCTYPE, Html, Signals, Trusted, html, js};

use crate::{
    BOOKS, Book, BookPage, Cart, CartLine, CartRegion, Home, Icon, MAX_QUANTITY, Order, find_book,
};

/// The classes of `style.css`: `.shelf` in a template is `class::SHELF`.
///
/// Written by hand, because there are few. An app with more generates the module:
/// <https://balduinlandolt.github.io/locksley/how-to/classes-from-css.html>.
mod class {
    pub(crate) const SHELF: &str = "shelf";
    pub(crate) const LINE: &str = "line";
    pub(crate) const COLUMNS: &str = "columns";
    pub(crate) const PROBLEM: &str = "problem";
}

/// The ids: `#cart` in a template is `id::CART`, `#line-(id)` the line of one book.
mod id {
    locksley::ids! { cart, cart-title, line-(u32), quantity, name }
}

/// What the browser keeps. Signals that start with `_` are not sent to the server.
#[derive(Default, Signals)]
pub(crate) struct ShopSignals {
    /// Whether a request is running.
    pub _busy: bool,
    /// What went wrong with the last request, or empty.
    pub _problem: String,
}

/// The signals: `$_busy` in a template is `signal::_busy`.
mod signal {
    pub(crate) use super::shop_signals::*;
}

/// The functions of `app.js`: `@keepFocus(..)` in `js!` is `action::keepFocus`.
mod action {
    locksley::js_stubs! {
        "app.js":
        fn requestProblem(shown: Str) -> Str;
        fn keepFocus(id: Str);
        fn isSecondClick() -> Bool;
        fn isKeptPage() -> Bool;
    }
}

const STYLE: &str = include_str!("style.css");
const SCRIPT: &str = include_str!("app.js");

/// A whole page: `content` beside the cart.
fn page(title: &str, content: &Html, in_cart: &Cart) -> Html {
    html! {
        (DOCTYPE)
        html lang="en" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width";
                title { (title) }
                link rel="icon" href=(Icon);
                style { (Trusted(STYLE)) }
                // Where `app.js` finds Datastar, and the hash that the browser checks it with.
                script type="importmap" {
                    r#"{
                        "imports": {
                            "datastar": "https://cdn.jsdelivr.net/gh/starfederation/datastar@v1.0.5/bundles/datastar.js"
                        },
                        "integrity": {
                            "https://cdn.jsdelivr.net/gh/starfederation/datastar@v1.0.5/bundles/datastar.js": "sha384-I5ZBss7tGk4woQRId7UUph5fK/sRNd610VQSd68g7pwCBr4VnUB9GwSvBez2roGF"
                        }
                    }"#
                }
                script type="module" { (Trusted(SCRIPT)) }
            }
            body data-signals=(ShopSignals::default()) {
                header { a href=(Home) { "Bookshop" } }
                p.problem
                    role="alert"
                    data-on:datastar-fetch=js!{
                        $_problem = @requestProblem($_problem);
                        @keepFocus(#cart)
                    }
                    // No event for five seconds: the server took the request and is silent.
                    data-on:datastar-fetch__debounce.5s=js!{
                        if $_busy {
                            $_problem = "The shop is slow to answer. Wait, or reload the page."
                        }
                    }
                    data-text=js!{ $_problem } {}
                div.columns {
                    main { (content) }
                    (cart(in_cart))
                }
            }
        }
    }
}

pub(crate) fn home(in_cart: &Cart) -> Html {
    let content = html! {
        h1 { "Books" }
        ul.shelf {
            @for book in &BOOKS {
                li {
                    a href=(BookPage { id: book.id }) { (book.title) }
                    " by " (book.author)
                }
            }
        }
    };
    page("Bookshop", &content, in_cart)
}

pub(crate) fn book_page(book: &Book, in_cart: &Cart) -> Html {
    let copies_in_cart = in_cart.get(&book.id).copied().unwrap_or(1);
    let content = html! {
        h1 { (book.title) }
        p { "by " (book.author) }
        (cart_form(
            book.id,
            &html! {
                label for=#quantity { "Copies" }
                " "
                select #quantity name="quantity" {
                    @for copies in 1..=MAX_QUANTITY {
                        option selected[copies == copies_in_cart] { (copies) }
                    }
                }
                " "
                button data-attr:aria-disabled=js!{ $_busy } { "Put in the cart" }
            },
        ))
    };
    page(book.title, &content, in_cart)
}

pub(crate) fn thanks_page(in_cart: &Cart) -> Html {
    let content = html! {
        h1 { "Thank you" }
        p { "The books are on their way." }
    };
    page("Thank you", &content, in_cart)
}

pub(crate) fn not_found(in_cart: &Cart) -> Html {
    let content = html! {
        h1 { "Not found" }
        p {
            "The shop has no such page. "
            a href=(Home) { "All books" }
        }
    };
    page("Not found", &content, in_cart)
}

// The forms work without JavaScript: the browser sends them to `action`. With it, Datastar
// sends them and the page stays.
//
// While a request runs, the buttons are `aria-disabled` and the forms send nothing. `disabled`
// would take the keyboard focus from the button.

/// A form that sets the quantity of a book, which one of its `fields` holds.
fn cart_form(book: u32, fields: &Html) -> Html {
    html! {
        form
            method="post"
            action=(CartLine { id: book })
            data-indicator=$_busy
            data-on:submit=js!{
                if !$_busy { @post(CartLine { id: book }, form, retryMaxCount = 3) }
            }
        {
            (fields)
        }
    }
}

/// The cart with the order form.
pub(crate) fn cart(in_cart: &Cart) -> Html {
    region(&html! {
        @if in_cart.is_empty() {
            p { "The cart is empty." }
        } @else {
            ul.shelf {
                @for (&id, copies) in in_cart {
                    @if let Some(book) = find_book(id) {
                        li #line-(id).line {
                            (copies) " x " (book.title)
                            (cart_form(
                                id,
                                &html! {
                                    button
                                        name="quantity"
                                        value="0"
                                        aria-label={ "Remove " (book.title) }
                                        data-attr:aria-disabled=js!{ $_busy }
                                        // After a quick answer the second click of a double
                                        // click would hit the next book.
                                        data-on:click=js!{
                                            if @isSecondClick() { evt.preventDefault() }
                                        }
                                    {
                                        "Remove"
                                    }
                                },
                            ))
                        }
                    }
                }
            }
            // `retry = never`: Datastar must not repeat an order after a network error.
            form
                method="post"
                action=(Order)
                data-indicator=$_busy
                data-on:submit=js!{ if !$_busy { @post(Order, form, retry = never) } }
            {
                label for=#name { "Your name" }
                " "
                // The pattern asks for more than spaces.
                input #name name="name" autocomplete="name" required pattern=".*\\S.*";
                " "
                button data-attr:aria-disabled=js!{ $_busy } { "Order" }
            }
        }
    })
}

/// The cart after an order.
pub(crate) fn thanks() -> Html {
    region(&html! { p { "Thank you. The books are on their way." } })
}

/// The element that the answers replace, found by its id.
///
/// A browser that goes back can show the page as it was in memory, with an old cart. Then the
/// region asks for the current cart, unless a request that will bring it is still running.
fn region(content: &Html) -> Html {
    let refresh = js! { if !$_busy && @isKeptPage() { @get(CartRegion, signals = none) } };
    html! {
        section #cart
            aria-labelledby=#cart-title
            aria-live="polite"
            tabindex="-1"
            data-indicator=$_busy
            data-on:pageshow__window=(refresh)
        {
            h2 #cart-title { "Cart" }
            (content)
        }
    }
}
