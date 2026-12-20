//! Reader reviews on a book page: the average, the list and the form for a new one.

use locksley::{Html, html, js};

use crate::routes::{PostReview, ReportReview};
use crate::views::{format, icons};
use crate::{Book, Customer, Review};

pub fn section(book: &Book, reviews: &[Review], customer: Option<&Customer>) -> Html {
    html! {
        section.reviews aria-labelledby=#review-form {
            // The heading carries the count, so it changes with every new review.
            h2.section-title {
                "Reviews"
                @if !reviews.is_empty() { " (" (reviews.len()) ")" }
            }
            @if let Some(average) = Review::average(reviews) {
                p.average {
                    (stars(average.round() as u8)) " " (format!("{average:.1}")) " out of 5"
                } // rounded for the stars only
            }

            /* The list comes before the form: most readers only read. */
            ul.review-list {
                @for review in reviews { (review_item(review)) }

                // An empty list still gets its element, for the patch.
            }
            @match customer {
                Some(customer) if customer.has_bought(book.id) => { (form(book)) }
                Some(_) => p.muted { "Only readers who bought the book here can review it." }
                None => p.muted {
                    a href="/sign-in" { "Sign in" }
                    " to write a review."
                }
            }
        }
    }
}

/// Five stars, `filled` of them filled.
pub fn stars(filled: u8) -> Html {
    html! {
        span.stars role="img" aria-label={ (filled) " of 5 stars" } {
            @for index in 0..5 { (icons::star(14, index < filled)) }
        }
    }
}

fn review_item(review: &Review) -> Html {
    html! {
        li.review {
            div.review-head {
                (stars(review.rating))
                strong { (review.title) }
            }
            p.review-meta {
                "By " (review.author_first_name) " on " (format::date(review.written_on))
                @if review.verified {
                    ", "
                    span.verified { "bought here" }
                }
            }
            /*
             * The text keeps its paragraphs; the author's line
             * breaks inside a paragraph are dropped.
             */
            @for paragraph in review.paragraphs() { p { (paragraph) } }
            div.review-foot {
                span.muted { (review.helpful) " readers found this helpful" }
                button.linkbtn
                    type="button" /* quiet on purpose */
                    data-on:click=js!{ @post(ReportReview { review: review.id }, signals = none) }
                {
                    "Report"
                }
            }
        }
    }
}

fn form(book: &Book) -> Html {
    html! {
        form #review-form.form-card
            data-on:submit__prevent=js!{
                // Both fields are needed; the server checks again.
                if $rating < 1 || $review_text.trim() == "" {
                    @focusId(#review-text)
                } else {
                    @post(PostReview { book: book.id }, signals = all)
                }
            }
        {
            fieldset.rating-field {
                legend { "Your rating" }
                @for value in 1..=5u8 {
                    label.rating-star {
                        input.sr type="radio" name="rating" value=(value) data-bind=$rating;
                        (icons::star(20, false))
                        span.sr {
                            (value)
                            @if value == 1 { " star" } @else { " stars" }
                        }
                    }
                }
            }
            label for=#review-text { "Your review" }
            textarea #review-text.input
                rows="6"
                maxlength="4000"
                aria-describedby=#review-hint
                data-bind=$review_text {}
            p #review-hint.muted {
                "Tell other readers what you liked or did not. "
                "Please leave out the ending."
            }
            div.form-foot { button.btn.btn-primary type="submit" { "Publish review" } }
        }
    }
}

/// A short summary for the card on the shelf page.
pub fn summary(reviews: &[Review]) -> Html {
    html! {
        @if let Some(average) = Review::average(reviews) {
            span.review-summary
                title={ (reviews.len()) " reviews, average " (format!("{average:.1}")) }
            {
                (stars(average.round() as u8))
                " (" (reviews.len()) ")"
            }
        } @else {
            span.muted { "No reviews yet" }
        }
    }
}

/// The staff pick on a book page, its note in guillemets.
pub fn staff_pick(name: &str, note: &str) -> Html {
    html! {
        aside.staff-pick {
            p { "\u{ab}" (note) "\u{bb}" }
            p.muted { "Recommended by " (name) ", who works in the shop" }
        }
    }
}
