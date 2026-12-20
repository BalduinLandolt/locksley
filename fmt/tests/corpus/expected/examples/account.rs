//! The customer's account: orders with their status, the address book and the
//! newsletter setting.

use locksley::{Html, html, js};

use crate::routes::{CancelOrder, Newsletter, OrderDetail, RemoveAddress};
use crate::views::{format, icons};
use crate::{Address, Customer, Order, OrderStatus};

pub fn account(customer: &Customer, orders: &[Order], addresses: &[Address]) -> Html {
    html! {
        h1 #page-title.page-title tabindex="-1" { "Hello, " (customer.first_name) }
        div.account-grid {
            section.card aria-labelledby=#page-title {
                h2.section-title { "Your orders" }
                @if orders.is_empty() {
                    p.muted { "No orders yet." }
                } @else {
                    (order_table(orders))
                }
            }
            section.card aria-label="Addresses" {
                h2.section-title { "Addresses" }
                (address_book(addresses))
            }
            section.card aria-label="Newsletter" { (newsletter(customer.newsletter)) }
        }
    }
}

fn order_table(orders: &[Order]) -> Html {
    html! {
        table.orders {
            thead {
                tr {
                    th scope="col" { "Order" }
                    th scope="col" { "Placed" }
                    th scope="col" { "Status" }
                    th.num scope="col" { "Total" }
                    th { span.sr { "Actions" } }
                }
            }
            tbody {
                @for order in orders {
                    tr #order-(order.id) {
                        td.mono {
                            a href=(OrderDetail { order: order.id }.path()) { (order.number) }
                        }
                        td { (format::date(order.placed_on)) }
                        td #order-(order.id)-status { (status(&order.status)) }
                        td.num { (format::price(order.total)) }
                        td {
                            @if order.status.can_cancel() {
                                button.linkbtn
                                    type="button"
                                    aria-describedby=(#order-(order.id) #order-(order.id)-status)
                                    data-on:click=js!{
                                        @post(CancelOrder { order: order.id }, signals = none)
                                    }
                                {
                                    "Cancel"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The status cell: a word, and for shipped orders the tracking link.
fn status(status: &OrderStatus) -> Html {
    html! {
        @match status {
            OrderStatus::Received => span.tag { "Received" },
            OrderStatus::Packed => span.tag { "Packed" },
            OrderStatus::Shipped { tracking: Some(url), .. } => {
                span.tag.tag-ok { "Shipped" }
                " "
                a href=(url) rel="noopener" target="_blank" { "Track it" }
            }
            OrderStatus::Shipped { tracking: None, on } => {
                span.tag.tag-ok { "Shipped" }
                " on " (format::date(*on))
            }
            OrderStatus::ReadyToCollect { until } => span.tag.tag-ok
                title={ "Until " (format::date(*until)) }
            {
                "Ready to collect"
            },
            OrderStatus::Cancelled => span.tag.tag-muted { "Cancelled" }
        }
    }
}

fn address_book(addresses: &[Address]) -> Html {
    html! {
        ul.addresses {
            @for (index, address) in addresses.iter().enumerate() {
                li.address {
                    address {
                        (address.name)
                        br;
                        (address.street)
                        br;
                        (address.postcode) " " (address.city)
                    }
                    @if index == 0 {
                        span.tag { "Default" }
                    } @else if address.is_billing {
                        span.tag { "Billing" }
                    } @else {
                        button.linkbtn
                            type="button"
                            data-on:click=js!{ @delete(RemoveAddress { index }, signals = none) }
                        {
                            "Remove"
                        }
                    }
                }
            }
        }
        a.btn.btn-ghost href="/account/addresses/new" { "Add an address" }
    }
}

fn newsletter(subscribed: bool) -> Html {
    html! {
        h2.section-title { "Newsletter" }
        label.switch {
            input.switch-input
                type="checkbox"
                role="switch"
                checked[subscribed]
                data-bind=$newsletter
                data-on:change=js!{ @put(Newsletter, signals = all) };
            span.switch-label {
                "Send me the monthly letter: new books, readings in the shop and the staff picks."
            }
        }
        p.muted.small data-show=js!{ $newsletter } style=[(!subscribed).then_some("display:none")] {
            "You can unsubscribe in every letter."
        }
    }
}

/// A countdown: how many orders are still on the way.
pub fn on_the_way(orders: &[Order]) -> Html {
    let mut open = orders.iter().filter(|order| order.status.is_open()).count();
    html! {
        ul.on-the-way {
            @while open > 0 {
                li { (icons::bag(12)) }
                @let _ = { open -= 1; };
            }
        }
    }
}

/// The order detail page.
pub fn order_page(order: &Order) -> Html {
    html! {
        h1 #page-title.page-title tabindex="-1" {
            "Order "
            span.mono { (order.number) }
        }
        p {
            "Placed on " (format::date(order.placed_on)) ", " (order.lines.len()) " books, "
            (format::price(order.total)) " in total."
        }
        table.order-lines {
            @for line in &order.lines {
                tr {
                    td { (line.quantity) " x" }
                    td { a href=(line.book.path()) { (line.book.title) } }
                    td.num { (format::price(line.total())) }
                }
            }
        }
    }
}
