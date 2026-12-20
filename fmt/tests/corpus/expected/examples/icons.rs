//! Inline SVG icons. Each takes its size in pixels; the stroke follows `currentColor`.

use locksley::{Html, html};

fn svg(size: u32, body: Html) -> Html {
    html! {
        svg.icon
            width=(size)
            height=(size)
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="2"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
            focusable="false"
        {
            (body)
        }
    }
}

pub fn lantern(size: u32) -> Html {
    svg(
        size,
        html! {
            path d="M9 3h6M10 3v2M14 3v2M7 9a5 5 0 0 1 10 0v7a3 3 0 0 1-3 3h-4a3 3 0 0 1-3-3z" {}
            path d="M12 11v4" {}
        },
    )
}

pub fn user(size: u32) -> Html {
    svg(
        size,
        html! { circle cx="12" cy="8" r="4" {} path d="M4 21a8 8 0 0 1 16 0" {} },
    )
}

pub fn bag(size: u32) -> Html {
    svg(
        size,
        html! {
            path d="M6 7h12l-1 13a2 2 0 0 1-2 2H9a2 2 0 0 1-2-2z" {}
            path d="M9 7V5a3 3 0 0 1 6 0v2" {}
        },
    )
}

pub fn star(size: u32, filled: bool) -> Html {
    html! {
        svg.icon.star.filled[filled]
            width=(size)
            height=(size)
            viewBox="0 0 24 24"
            aria-hidden="true"
        {
            path
                d="M12 2.5l2.9 6 6.6.9-4.8 4.6 1.2 6.5L12 17.4l-5.9 3.1 1.2-6.5L2.5 9.4l6.6-.9z"
                fill=(if filled { "currentColor" } else { "none" })
                stroke="currentColor" {}
        }
    }
}

pub fn close(size: u32) -> Html {
    svg(size, html! { path d="M6 6l12 12M18 6L6 18" {} })
}

pub fn info(size: u32) -> Html {
    svg(
        size,
        html! {
            circle cx="12" cy="12" r="9" {}
            path d="M12 8h.01M11 12h1v5h1" {}
        },
    )
}

pub fn chevron(size: u32, open: bool) -> Html {
    html! {
        svg.icon.chevron.open[open]
            width=(size)
            height=(size)
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
        {
            path d="M9 6l6 6-6 6" {}
        }
    }
}

pub fn trash(size: u32) -> Html {
    svg(
        size,
        html! {
            path
                d="M4 7h16M10 11v6M14 11v6M6 7l1 12a2 2 0 0 0 2 2h6a2 2 0 0 0 2-2l1-12M9 7V4h6v3" {}
        },
    )
}

/// The spinner of a pending request: a circle with an animated arc.
pub fn spinner(size: u32) -> Html {
    html! {
        svg.icon.spinner
            width=(size)
            height=(size)
            viewBox="0 0 50 50"
            role="img"
            aria-label="Loading"
        {
            circle.track cx="25" cy="25" r="20" fill="none" stroke-width="5" {}
            circle.arc
                cx="25"
                cy="25"
                r="20"
                fill="none"
                stroke-width="5"
                stroke-dasharray="90 150"
                stroke-dashoffset="0"
            {
                animateTransform
                    attributeName="transform"
                    type="rotate"
                    from="0 25 25"
                    to="360 25 25"
                    dur="0.9s"
                    repeatCount="indefinite" {}
            }
        }
    }
}

/// The shop's logo in the footer, larger and with a title for screen readers.
pub fn logo() -> Html {
    html! {
        svg.logo
            width="120"
            height="32"
            viewBox="0 0 120 32"
            role="img"
            aria-labelledby=#page-title
        {
            title { "Paper Lantern Books" }
            path
                d="M4 4h10a6 6 0 0 1 0 12H8v12H4zM8 8v4h6a2 2 0 0 0 0-4zM24 28V4h4v20h10v4zM44 4h4v24h-4zM56 4h14v4H60v6h8v4h-8v10h-4z"
                fill="currentColor" {}
        }
    }
}

pub fn check(size: u32) -> Html {
    svg(size, html! { path d="M5 12l5 5L20 7" {} })
}

pub fn plus(size: u32) -> Html {
    svg(size, html! { path d="M12 5v14M5 12h14" {} })
}

pub fn minus(size: u32) -> Html {
    svg(size, html! { path d="M5 12h14" {} })
}

pub fn search(size: u32) -> Html {
    svg(size, html! { circle cx="11" cy="11" r="7" {} path d="M20 20l-3.5-3.5" {} })
}

pub fn arrow_left(size: u32) -> Html {
    svg(size, html! { path d="M19 12H5M11 6l-6 6 6 6" {} })
}

pub fn arrow_right(size: u32) -> Html {
    svg(size, html! { path d="M5 12h14M13 6l6 6-6 6" {} })
}

pub fn calendar(size: u32) -> Html {
    svg(
        size,
        html! {
            rect x="3" y="5" width="18" height="16" rx="2" {}
            path d="M3 10h18M8 3v4M16 3v4" {}
        },
    )
}

pub fn heart(size: u32, filled: bool) -> Html {
    html! {
        svg.icon.heart.filled[filled]
            width=(size)
            height=(size)
            viewBox="0 0 24 24"
            aria-hidden="true"
        {
            path
                fill=(if filled { "currentColor" } else { "none" })
                stroke="currentColor"
                d="M12 20s-7-4.4-7-10a4 4 0 0 1 7-2.6A4 4 0 0 1 19 10c0 5.6-7 10-7 10z" {}
        }
    }
}

/// The open book of the reading-room sign: one path, longer than a line.
pub fn open_book(size: u32) -> Html {
    svg(
        size,
        html! {
            path d="M2 5.5C4.5 4 8 3.6 11 5.2c.6.3 1.4.3 2 0C16 3.6 19.5 4 22 5.5v13c-2.5-1.5-6-1.9-9-.3-.6.3-1.4.3-2 0-3-1.6-6.5-1.2-9 .3zM12 5.5v13.5" {}
        },
    )
}
