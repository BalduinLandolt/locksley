//! The cart drawer: its lines with quantity steppers, the totals and the way to the
//! checkout. Opening it fetches this markup (`CartPanel`); the steppers post at once.

use locksley::js::{Bool, Js, Stmts};
use locksley::{Html, html, js};

use crate::routes::{CartLineQuantity, CartRemove, Checkout};
use crate::views::{format, icons};
use crate::{Cart, CartLine};

const POP_GIFT: &str = "gift";

/// Closes the drawer and gives the focus back to the cart button.
fn close() -> Js<Stmts> {
    js! { $cart_open = false; @focusId(#cart-button) }
}

/// True while the drawer is open and nothing in it is pending.
fn idle() -> Js<Bool> {
    js! { $cart_open && !$cart_busy }
}

pub fn panel(cart: &Cart) -> Html {
    let close = close();
    html! {
        aside #cart-panel.drawer
            role="dialog"
            aria-modal="true"
            aria-labelledby=#cart-total
            data-show=js!{ $cart_open }
            // Escape closes an open popover first, then the drawer.
            data-on:keydown__window=js!{
                if evt.key == "Escape" { if $pop != "" { $pop = "" } else { close } }
            }
        {
            button.drawer-backdrop
                type="button"
                aria-label="Close the cart"
                data-on:click=(close.clone()) {}
            div.drawer-card {
                header.drawer-head {
                    h2.drawer-title { "Your cart" }
                    button.iconbtn.push-right
                        type="button"
                        aria-label="Close"
                        data-on:click=(close)
                    {
                        (icons::close(16))
                    }
                }
                @if cart.lines.is_empty() {
                    p.empty {
                        "The cart is empty. "
                        a href="/" { "Find a book" }
                        "."
                    }
                } @else {
                    ul.cart-lines {
                        @for line in &cart.lines { (cart_line(line)) }
                    }
                    (gift_option(cart))
                    (totals(cart))
                }
            }
        }
    }
}

fn cart_line(line: &CartLine) -> Html {
    let minus = js! { if $(line.signal()) > 1 { $(line.signal()) = @less($(line.signal())) } };
    html! {
        li.cart-line data-signals=(line.initial_signal()) {
            img.cart-cover src=(line.book.cover_url()) alt="" width="48" height="72";
            div.cart-line-body {
                a.cart-line-title href=(line.book.path()) { (line.book.title) }
                span.muted { (line.book.author) }
            }
            div.stepper role="group" aria-label={ "Quantity of " (line.book.title) } {
                button.stepper-btn
                    type="button"
                    aria-label="One less"
                    data-attr:disabled=js!{ $(line.signal()) <= 1 }
                    data-on:click=(minus)
                {
                    "-"
                }
                input #line-(line.id)-quantity.stepper-value
                    type="number"
                    min="1"
                    max="9"
                    readonly
                    data-bind=(line.signal())
                    data-on:change__debounce.400ms=js!{
                        @patch(CartLineQuantity { line: line.id }, signals = all)
                    };
                button.stepper-btn
                    type="button"
                    aria-label="One more"
                    data-attr:disabled=js!{ $(line.signal()) >= 9 }
                    data-on:click=js!{
                        $(line.signal()) = @more($(line.signal()));
                        @patch(CartLineQuantity { line: line.id }, signals = all)
                    }
                {
                    "+"
                }
            }
            span.num { (format::price(line.total())) }
            button.iconbtn
                type="button"
                aria-label="Remove"
                data-on:click=js!{
                    @delete(CartRemove { line: line.id }, signals = none);
                    el.blur()
                }
            {
                (icons::trash(16))
            }
        }
    }
}

/// Gift wrap and a card text, in a popover.
fn gift_option(cart: &Cart) -> Html {
    html! {
        div.gift {
            button.chipbtn
                type="button"
                aria-haspopup="true"
                data-attr:aria-expanded=js!{ $pop == POP_GIFT }
                data-on:click=js!{ $pop = $pop == POP_GIFT ? "" : POP_GIFT }
            {
                (icons::info(14)) "Gift wrap"
                @if cart.gift_wrap { span.chip-value { " (yes)" } }
            }
            div.pop
                role="group"
                aria-label="Gift wrap"
                style="display:none"
                data-show=js!{ $pop == POP_GIFT }
            {
                label.check {
                    input type="checkbox" checked[cart.gift_wrap] data-bind=$gift_wrap;
                    " Wrap it, " (format::price(crate::GIFT_WRAP_PRICE)) " per book"
                }
                label.field {
                    "Card text"
                    textarea.ghostinput
                        rows="3"
                        maxlength="200"
                        placeholder="A few words for the card (optional)"
                        data-bind=$gift_text {}
                }
                p.muted data-text=js!{ $gift_text.length > 180 ? "Nearly full" : "" } {}
            }
        }
    }
}

fn totals(cart: &Cart) -> Html {
    html! {
        dl #cart-total.totals {
            dt { "Books" }
            dd.num { (format::price(cart.subtotal())) }
            @if cart.gift_wrap {
                dt { "Gift wrap" }
                dd.num { (format::price(cart.wrap_total())) }
            }
            dt { "Delivery" }
            dd.num {
                @if cart.free_delivery() {
                    "free"
                } @else {
                    (format::price(cart.delivery()))
                }
            }
            dt.total { "Total" }
            dd.num.total { (format::price(cart.total())) }
        }
        a.btn.btn-primary.btn-wide href=(Checkout.path()) data-attr:aria-disabled=js!{ !(idle()) } {
            "Go to checkout"
        }
        p.muted.small { "You can still change the cart on the next page." }
    }
}

/// The badge on the cart button, patched after every change.
pub fn badge(count: usize) -> Html {
    html! {
        span.badge
            data-signals:cart_count=(count)
            data-text=js!{ $cart_count > 9 ? "9+" : $cart_count }
        {
            (count)
        }
    }
}

/// A multi-statement action with an `else if` chain, expanded by width.
pub fn stepper_keys(line: &CartLine) -> Html {
    html! {
        div.stepper-keys
            tabindex="0"
            data-on:keydown=js!{
                if evt.key == "ArrowUp" {
                    $(line.signal()) = @more($(line.signal()))
                } else if evt.key == "ArrowDown" {
                    $(line.signal()) = @less($(line.signal()))
                } else if evt.key == "Delete" {
                    @delete(CartRemove { line: line.id }, signals = none)
                } else {
                    evt.stopPropagation()
                }
            }
        {
            (line.quantity)
        }
    }
}
