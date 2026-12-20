//! The element ids of the bookshop. Templates write `#cart-panel` or `for=#search-input`
//! and get the constants checked; families take a typed hole (`#book-(id)`).

locksley::ids! {
    /// The heading of every page; it takes the focus after a navigation.
    page-title,
    /// The search box in the top bar.
    search-input,
    search-results,
    search-hint,
    /// The cart drawer and its button.
    cart-panel,
    cart-button,
    cart-total,
    /// The checkout form and its fields.
    checkout-form,
    checkout-name,
    checkout-email,
    checkout-street,
    checkout-city,
    checkout-postcode,
    checkout-error,
    checkout-terms,
    /// The review form on a book page.
    review-form,
    review-text,
    review-rating,
    review-hint,
    /// Hosts for answers that append.
    toast,
    effects,
    /// Families: one per book, shelf or order.
    book-(BookId),
    book-title-(BookId),
    book-price-(BookId),
    book-stock-(BookId),
    shelf-(ShelfId)-menu,
    shelf-(ShelfId)-toggle,
    order-(OrderId),
    order-(OrderId)-status,
    line-(LineId)-quantity,
}

/// Book ids in Rust code: `id! {book-(book.id)}`.
pub fn book_anchor(book: BookId) -> locksley::Id<'static> {
    locksley::id! {book-(book)}
}
