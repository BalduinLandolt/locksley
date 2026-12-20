//! The checkout: address, delivery choice, payment note and the order summary. The
//! form posts once; errors come back as a patch of `#checkout-error`.

use locksley::{Html, html, js};

use crate::routes::{PlaceOrder, ValidatePostcode};
use crate::views::{format, icons, id};
use crate::{Address, Cart, Delivery, FieldError};

pub fn checkout(cart: &Cart, address: Option<&Address>, errors: &[FieldError]) -> Html {
    html! {
        h1 #page-title.page-title tabindex="-1" { "Checkout" }
        div.checkout {
            form #checkout-form.form-card
                method="post"
                action=(PlaceOrder.path())
                novalidate
                data-on:submit__prevent=js!{ @post(PlaceOrder, signals = all) }
            {
                fieldset.fieldset {
                    legend { "Where should it go?" }
                    (field("Full name", id::CHECKOUT_NAME, "name", "name", address.map(|a| a.name.as_str())))
                    (field("Email", id::CHECKOUT_EMAIL, "email", "email", None))
                    (field("Street and number", id::CHECKOUT_STREET, "street", "street-address", address.map(|a| a.street.as_str())))
                    div.field-row {
                        div.field.field-narrow {
                            label for=#checkout-postcode { "Postcode" }
                            input #checkout-postcode.input
                                type="text"
                                name="postcode"
                                inputmode="numeric"
                                autocomplete="postal-code"
                                value=[address.map(|a| &a.postcode)]
                                data-on:blur=js!{ @get(ValidatePostcode, signals = all) }
                                required;
                        }
                        (field("Town", id::CHECKOUT_CITY, "city", "address-level2", address.map(|a| a.city.as_str())))
                    }
                }
                fieldset.fieldset {
                    legend { "Delivery" }
                    @for option in Delivery::ALL {
                        label.radio-card {
                            input
                                type="radio"
                                name="delivery"
                                value=(option.key())
                                checked[option == cart.delivery_choice]
                                data-bind=$delivery;
                            span.radio-title { (option.label()) }
                            span.muted { (option.description()) }
                            span.num.push-right {
                                @if option.price() == 0 {
                                    "free"
                                } @else {
                                    (format::price(option.price()))
                                }
                            }
                        }
                    }
                }
                fieldset.fieldset {
                    legend { "Payment" }
                    p.muted {
                        "You pay on delivery or in the shop. We send an invoice by email;"
                        " it is due within 30 days."
                    }
                }
                label.check {
                    input #checkout-terms
                        type="checkbox"
                        name="terms"
                        required
                        aria-describedby=(#checkout-error #checkout-terms);
                    " I have read the "
                    a href="/terms" target="_blank" { "terms of sale" }
                    "."
                }
                (error_list(errors))
                div.form-foot {
                    a.btn.btn-ghost href="/cart" { "Back to the cart" }
                    button.btn.btn-primary
                        type="submit"
                        data-indicator=$placing
                        data-attr:disabled=js!{ $placing || $delivery == "" }
                    {
                        span data-show=js!{ !$placing } { "Place order" }
                        span style="display:none" data-show=js!{ $placing } {
                            (icons::spinner(16)) " Placing the order"
                        }
                    }
                }
            }
            (summary(cart))
        }
    }
}

/// A labelled text input with its autocomplete hint and an optional value.
fn field(
    label: &str,
    id: locksley::Id<'_>,
    name: &str,
    autocomplete: &str,
    value: Option<&str>,
) -> Html {
    html! {
        div.field {
            label for=(id) { (label) }
            input #(id).input
                type="text"
                name=(name)
                autocomplete=(autocomplete)
                value=[value]
                required;
        }
    }
}

fn error_list(errors: &[FieldError]) -> Html {
    html! {
        div #checkout-error.form-error role="alert" {
            @if !errors.is_empty() {
                p {
                    strong {
                        "Please check " (errors.len())
                        @if errors.len() == 1 {
                            " field"
                        } @else {
                            " fields"
                        }
                        ":"
                    }
                }
                ul {
                    @for error in errors {
                        li { a href=(format!("#{}", error.field)) { (error.message) } }
                    }
                }
            }
        }
    }
}

/// The order summary next to the form.
fn summary(cart: &Cart) -> Html {
    html! {
        aside.summary.card aria-label="Order summary" {
            h2.section-title { "Your order" }
            ul.summary-lines {
                @for line in &cart.lines {
                    li.summary-line {
                        span.grow { (line.quantity) " x " (line.book.title) }
                        span.num { (format::price(line.total())) }
                    }
                }
            }
            dl.totals {
                dt { "Total" }
                dd.num { (format::price(cart.total())) }
            }
            @let saved: u32 = cart.lines.iter().map(|line| line.saving()).sum();
            @if saved > 0 { p.saving { "You save " (format::price(saved)) " on list prices." } }
        }
    }
}

/// The thank-you page after the order went through.
pub fn placed(order: &crate::Order) -> Html {
    html! {
        section.placed aria-labelledby=#page-title {
            h1 #page-title.page-title tabindex="-1" { "Thank you, " (order.customer_name) "!" }
            p {
                "Your order number is "
                strong.mono { (order.number) }
                ". "
                "We have sent the details to " (order.email) "."
            }
            p.muted {
                @match order.delivery {
                    Delivery::Collect => {
                        "It will be ready for you in the shop from " (format::date(order.ready_on))
                        "."
                    }
                    Delivery::Post | Delivery::Express => {
                        "It leaves us on " (format::date(order.ships_on)) "; "
                        "you get a tracking link by email."
                    }
                }
            }
            a.btn href="/" { "Back to the shop" }
        }
    }
}
