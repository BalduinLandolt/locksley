//! Readings and book clubs in the shop: the calendar, an event's page and the sign-up.

use locksley::{Html, html, js};

use crate::routes::{CancelSeat, ReserveSeat};
use crate::views::{format, icons};
use crate::{Customer, Event, EventKind};

pub fn calendar(events: &[Event], customer: Option<&Customer>) -> Html {
    html! {
        h1 #page-title.page-title tabindex="-1" { "In the shop" }
        "Readings, book clubs and signings. " (events.len()) " coming up."
        @for (month, group) in Event::by_month(events) {
            section.month {
                h2.month-title { (month) }
                ol.events {
                    @for event in group { li { (event_card(event, customer)) } }
                }
            }
        }
    }
}

fn event_card(event: &Event, customer: Option<&Customer>) -> Html {
    let reserved = customer.is_some_and(|customer| event.has_seat(customer.id));
    html! {
        article.event.event-full[event.is_full()] {
            div.event-date {
                span.event-day { (event.date.day()) }
                span.event-weekday { (format::date(event.date)) }
            }
            div.event-body {
                h3.event-title { a href=(event.path()) { (event.title) } }
                p.event-meta {
                    (kind(&event.kind)) ", " (event.starts) " to " (event.ends)
                    @if let Some(guest) = &event.guest {
                        ", with "
                        strong { (guest) }
                    }
                }
                @if event.is_full() && !reserved {
                    p.muted {
                        "Fully booked. "
                        "Ask at the counter about the waiting list, which usually moves in the last week."
                    }
                } @else if reserved {
                    p.ok {
                        (icons::bag(12)) " You have a seat. "
                        a href=(event.path()) { "Details" }
                    }
                } @else if event.seats_left() < 5 {
                    p.low { "Only " (event.seats_left()) " seats left." }
                } @else {
                    p.muted { (event.seats_left()) " seats free" }
                }
            }
        }
    }
}

fn kind(kind: &EventKind) -> Html {
    html! {
        @match kind {
            EventKind::Reading => "Reading",
            EventKind::Club { book } => {
                "Book club on "
                em { (book) }
            }
            EventKind::Signing => "Signing",
            EventKind::Other(label) => (label),
        }
    }
}

pub fn event_page(event: &Event, customer: Option<&Customer>) -> Html {
    let reserved = customer.is_some_and(|customer| event.has_seat(customer.id));
    html! {
        article.event-page aria-labelledby=#page-title {
            p.muted { (kind(&event.kind)) }
            h1 #page-title.page-title tabindex="-1" { (event.title) }
            p.lead {
                "On " (format::date(event.date)) " from " (event.starts) " to " (event.ends)
                ", in the reading room upstairs. Doors open half an hour before; tea is on the house."
            }
            @for paragraph in &event.description { p { (paragraph) } }
            div.event-actions {
                @if reserved {
                    button.btn.btn-ghost
                        type="button"
                        data-on:click=js!{ @delete(CancelSeat { event: event.id }, signals = none) }
                    {
                        "Give up my seat"
                    }
                } @else if event.is_full() {
                    p.muted { "Fully booked." }
                } @else if customer.is_some() {
                    label.field.field-narrow {
                        "Seats"
                        select.input data-bind=$seats {
                            @for count in 1..=event.seats_left().min(4) {
                                option value=(count) { (count) }
                            }
                        }
                    }
                    button.btn.btn-primary
                        type="button"
                        data-indicator=$reserving
                        data-on:click=js!{ @post(ReserveSeat { event: event.id }, signals = all) }
                    {
                        "Reserve"
                    }
                } @else {
                    a.btn href="/sign-in" { "Sign in to reserve" }
                }
            }
        }
    }
}

/// The ticket line in an email-like confirmation; short pieces wrap at narrow widths.
pub fn ticket(event: &Event, name: &str, seats: u8) -> Html {
    html! {
        p.ticket {
            (seats) " seats for " (name) " at " (event.title) ", " (format::date(event.date))
            ", from " (event.starts) "."
        }
        p.ticket-small {
            "Bring this page or say your name at the door, "
            (name)
            "."
        }
    }
}

/// The banner on the home page while an event is on today.
pub fn today_banner(event: Option<&Event>) -> Html {
    html! {
        @if let Some(event) = event {
            div.banner role="status" {
                "Today at " (event.starts) ": "
                a href=(event.path()) { (event.title) }
            }
        }
    }
}

/// The visually hidden live region the reserve answer writes to.
pub fn announce(text: &str) -> Html {
    html! { p.sr aria-live="polite" { (text) } }
}
