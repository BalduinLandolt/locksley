//! A small bookshop: Locksley with axum and Datastar.
//!
//! The routes, the state and the handlers are here, the templates in `views.rs`.

mod views;

#[cfg(test)]
mod tests;

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use axum::{
    Form, Router,
    extract::{Request, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    middleware::{Next, from_fn_with_state},
    response::{IntoResponse, Redirect, Response},
};
use axum_extra::routing::{RouterExt, TypedPath};
use locksley::Html;
use serde::Deserialize;

// The router and the templates share these types, so a link cannot name another path than
// the one that is served.

#[derive(TypedPath)]
#[typed_path("/")]
struct Home;

#[derive(TypedPath, Deserialize)]
#[typed_path("/books/{id}")]
struct BookPage {
    id: u32,
}

/// The cart region alone, for a page that is shown again.
#[derive(TypedPath)]
#[typed_path("/cart")]
struct CartRegion;

/// How many copies of a book are in the cart.
#[derive(TypedPath, Deserialize)]
#[typed_path("/cart/{id}")]
struct CartLine {
    id: u32,
}

#[derive(TypedPath)]
#[typed_path("/order")]
struct Order;

#[derive(TypedPath)]
#[typed_path("/thanks")]
struct Thanks;

#[derive(TypedPath)]
#[typed_path("/icon.svg")]
struct Icon;

struct Book {
    id: u32,
    title: &'static str,
    author: &'static str,
}

const BOOKS: [Book; 3] = [
    Book {
        id: 1,
        title: "Middlemarch",
        author: "George Eliot",
    },
    Book {
        id: 2,
        title: "Frankenstein",
        author: "Mary Shelley",
    },
    Book {
        id: 3,
        title: "The Time Machine",
        author: "H. G. Wells",
    },
];

/// The most copies of one book in the cart.
const MAX_QUANTITY: u32 = 5;

fn find_book(id: u32) -> Option<&'static Book> {
    BOOKS.iter().find(|book| book.id == id)
}

/// How many copies of which book, by the book's id.
type Cart = BTreeMap<u32, u32>;

/// The one cart of the shop, shared by all visitors.
#[derive(Clone, Default)]
struct Shop(Arc<Mutex<Cart>>);

impl Shop {
    fn cart(&self) -> MutexGuard<'_, Cart> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

async fn home(_: Home, State(shop): State<Shop>) -> Html {
    views::home(&shop.cart())
}

async fn book_page(
    BookPage { id }: BookPage,
    State(shop): State<Shop>,
) -> Result<Html, StatusCode> {
    let book = find_book(id).ok_or(StatusCode::NOT_FOUND)?;
    Ok(views::book_page(book, &shop.cart()))
}

async fn thanks(_: Thanks, State(shop): State<Shop>) -> Html {
    views::thanks_page(&shop.cart())
}

async fn icon(_: Icon) -> impl IntoResponse {
    let svg = [(header::CONTENT_TYPE, "image/svg+xml")];
    (svg, include_str!("icon.svg"))
}

async fn cart_region(_: CartRegion, State(shop): State<Shop>) -> Html {
    views::cart(&shop.cart())
}

/// The answer to a form.
///
/// Datastar gets the cart region alone and puts it in the place of the element with the same
/// id. Before Datastar runs, or without JavaScript, the browser sends the form itself and
/// goes to `next`.
fn answer(headers: &HeaderMap, region: Html, next: &str) -> Response {
    if headers.contains_key("datastar-request") {
        region.into_response()
    } else {
        Redirect::to(next).into_response()
    }
}

/// The page with the form.
fn back(headers: &HeaderMap) -> &str {
    let page = headers.get(header::REFERER);
    page.and_then(|page| page.to_str().ok()).unwrap_or("/")
}

// A status such as 422 is for a request that the page does not send: the forms offer only
// valid values, and the browser checks them.

#[derive(Deserialize)]
struct CartFields {
    quantity: u32,
}

/// Sets the quantity; 0 removes the book. Sent twice, it does the same as once.
async fn set_quantity(
    CartLine { id }: CartLine,
    State(shop): State<Shop>,
    headers: HeaderMap,
    Form(fields): Form<CartFields>,
) -> Response {
    if find_book(id).is_none() || fields.quantity > MAX_QUANTITY {
        return StatusCode::UNPROCESSABLE_ENTITY.into_response();
    }
    let mut cart = shop.cart();
    if fields.quantity == 0 {
        cart.remove(&id);
    } else {
        cart.insert(id, fields.quantity);
    }
    answer(&headers, views::cart(&cart), back(&headers))
}

#[derive(Deserialize)]
struct OrderFields {
    name: String,
}

async fn order(
    _: Order,
    State(shop): State<Shop>,
    headers: HeaderMap,
    Form(fields): Form<OrderFields>,
) -> Response {
    if fields.name.trim().is_empty() {
        return StatusCode::UNPROCESSABLE_ENTITY.into_response();
    }
    // The order empties the cart, so the same order sent again finds nothing. No page can rule
    // that out: a browser may repeat a request by itself when the connection breaks.
    let mut cart = shop.cart();
    if cart.is_empty() {
        return answer(&headers, views::cart(&cart), back(&headers));
    }
    cart.clear();
    answer(&headers, views::thanks(), &Thanks.to_string())
}

/// What all answers have in common.
async fn finish(State(shop): State<Shop>, request: Request, next: Next) -> Response {
    let is_page = request.method() == Method::GET;
    let mut response = next.run(request).await;
    // An unknown path, book or number, whoever refused it.
    if is_page && response.status().is_client_error() {
        let page = views::not_found(&shop.cart());
        response = (StatusCode::NOT_FOUND, page).into_response();
    }
    // Otherwise the browser shows an old cart from its cache when the visitor goes back.
    let no_store = HeaderValue::from_static("no-store");
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, no_store);
    response
}

fn app() -> Router {
    let shop = Shop::default();
    Router::new()
        .typed_get(home)
        .typed_get(book_page)
        .typed_get(thanks)
        .typed_get(icon)
        .typed_get(cart_region)
        .typed_post(set_quantity)
        .typed_post(order)
        .layer(from_fn_with_state(shop.clone(), finish))
        .with_state(shop)
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> std::io::Result<()> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await?;
    println!("The bookshop is at http://{}", listener.local_addr()?);
    axum::serve(listener, app()).await
}
