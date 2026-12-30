// Derived from maud-0.28.0/src/lib.rs.

#![no_std]

//! HTML templates for Rust, derived from [Maud], with checked classes, ids and Datastar
//! attributes.
//!
//! The template syntax is Maud 0.28's. Literal classes and ids are checked against
//! constants in scope (`.book-list` is `class::BOOK_LIST`, `#page-title` is
//! `id::PAGE_TITLE`, declared with [`ids!`]). The book describes the syntax and the
//! rules: <https://balduinlandolt.github.io/locksley/>.
//!
//! [Maud]: https://github.com/lambda-fairy/maud

extern crate alloc;

use alloc::{
    borrow::Cow,
    boxed::Box,
    string::{String, ToString},
    vec::Vec,
};
use core::fmt::{self, Arguments, Display, Write};

/// Constructs an [`Html`] value using Maud's template syntax.
///
/// # Examples
///
/// Simple example:
///
/// ```
/// use locksley::html;
///
/// let name = "Lyra";
/// let template = html! {
///     p { "Hi, " (name) "!" }
/// };
/// assert_eq!(template.into_string(), "<p>Hi, Lyra!</p>");
/// ```
///
/// If there is no dynamic content in the template, the result is `const`:
///
/// ```
/// use locksley::{Html, html};
///
/// const ANALYTICS: Html = html! {
///     script { "startAnalytics();" }
/// };
/// assert_eq!(ANALYTICS.into_string(), "<script>startAnalytics();</script>");
/// ```
pub use locksley_macros::html;

/// Constructs an [`HtmlLazy`] fragment using Maud's template syntax.
///
/// Unlike [`html!`], this macro defers rendering until the fragment is appended
/// to an [`Output`]. It writes directly into the output buffer instead of
/// allocating an intermediate `String`. This can avoid repeated allocations
/// when composing many nested templates.
///
/// # Example
///
/// ```
/// use locksley::{html, html_lazy};
///
/// let item = html_lazy! { li { "Lyra Heartstrings" } };
/// let list = html! {
///     ul {
///         (item)
///         (html_lazy! { li { "Sweetie Drops" } })
///     }
/// };
/// assert_eq!(
///     list.into_string(),
///     "<ul><li>Lyra Heartstrings</li><li>Sweetie Drops</li></ul>",
/// );
/// ```
pub use locksley_macros::html_lazy;

/// Declares ids for templates: a `pub(crate) const` [`Id`] per fixed id and a
/// `pub(crate) fn` per id family.
///
/// Declare them in a module named `id`: a literal id in a template (`#page-title`)
/// refers to the constant in the `id` module in scope (`id::PAGE_TITLE`). The rules:
/// <https://balduinlandolt.github.io/locksley/how-to/ids-and-families.html>.
///
/// ```
/// mod id {
///     locksley::ids! {
///         /// The page heading.
///         page-title,
///         new-title,
///     }
/// }
///
/// let page = locksley::html! {
///     h1 #page-title { "Tasks" }
///     label for=#new-title { "Title" }
///     input #new-title type="text";
/// };
/// assert_eq!(
///     page.into_string(),
///     concat!(
///         r#"<h1 id="page-title">Tasks</h1><label for="new-title">Title</label>"#,
///         r#"<input id="new-title" type="text">"#,
///     ),
/// );
/// assert_eq!(id::PAGE_TITLE.to_string(), "page-title");
/// ```
///
/// An id family has typed holes, written like the id it renders:
///
/// ```
/// mod id {
///     locksley::ids! {
///         /// A task row.
///         task-(i64),
///         /// An admin row's slot.
///         user-(i64)-access,
///         /// A row indicator by menu level.
///         row-(&'static str)-(i64),
///     }
/// }
///
/// let (task, level) = (7, "priority");
/// let page = locksley::html! {
///     div #task-(task) {
///         button #user-(task)-access { "Deactivate" }
///         button #row-(level)-(task) { "Priority" }
///         label for=#task-(task) { "Row" }
///     }
/// };
/// assert_eq!(
///     page.into_string(),
///     concat!(
///         r#"<div id="task-7"><button id="user-7-access">Deactivate</button>"#,
///         r#"<button id="row-priority-7">Priority</button>"#,
///         r#"<label for="task-7">Row</label></div>"#,
///     ),
/// );
/// assert_eq!(locksley::id!{row-(level)-(task)}.to_string(), "row-priority-7");
/// ```
pub use locksley_macros::ids;

/// The [`Id`] of an id family member in Rust code: `id!{row-link-(row)}`.
///
/// It calls the family's function in the `id` module in scope. A fixed id is its
/// constant (`id::PAGE_TITLE`); `id!{page-title}` is an error. Write it with braces:
/// rustfmt rewrites the input of `id!(..)` and `id![..]`.
///
/// ```
/// mod id {
///     locksley::ids! { row-link-(i64) }
/// }
///
/// let row = 12;
/// let trigger = locksley::id!{row-link-(row)};
/// assert_eq!(trigger.to_string(), "row-link-12");
/// let link = locksley::html! { a #(trigger) href="#" { "Open" } };
/// assert_eq!(link.into_string(), r##"<a id="row-link-12" href="#">Open</a>"##);
/// ```
pub use locksley_macros::id;

/// A typed Datastar expression (feature `datastar`): a [`js::Js`] value whose kind
/// rustc checks.
///
/// `$name` is the signal `signal::name`, `#name` the id `id::NAME`, `@post(route)` a
/// backend action, `@name(args)` the app JS function `action::name`; Rust values are
/// JSON data. The grammar and the kinds:
/// <https://balduinlandolt.github.io/locksley/reference/js.html>.
///
/// ```
/// use locksley::{Signals, html, js};
///
/// #[derive(Signals)]
/// struct PageSignals {
///     pop: String,
///     count: i64,
/// }
///
/// mod signal {
///     pub(crate) use super::page_signals::*;
/// }
///
/// const MENU: &str = "menu";
///
/// fn main() {
///     let toggle = js! { $pop = $pop == MENU ? "" : MENU };
///     let markup = html! {
///         button data-on:click=(toggle) data-attr:aria-expanded=js!{ $pop == MENU } { "Menu" }
///         p data-show=js!{ $count > 0 } { "Some" }
///     };
///     assert_eq!(
///         markup.into_string(),
///         concat!(
///             r#"<button data-on:click="$pop = $pop === &quot;menu&quot; ? &quot;&quot; : &quot;menu&quot;" "#,
///             r#"data-attr:aria-expanded="String($pop === &quot;menu&quot;)">Menu</button>"#,
///             r#"<p data-show="$count &gt; 0">Some</p>"#,
///         ),
///     );
/// }
/// ```
#[cfg(feature = "datastar")]
pub use locksley_macros::js;

/// Declares the stubs of an app's JS functions (feature `datastar`), each checked against
/// its JS file at compile time; [`js!`] calls them as `@name(..)`.
///
/// The line grammar, the checks and their limits:
/// <https://balduinlandolt.github.io/locksley/how-to/js-actions.html>. Not compiled here: it
/// reads an app's file.
///
/// ```ignore
/// mod action {
///     locksley::js_stubs! {
///         "../static/js/actions/menu.js":
///         /// The left edge of the menu, kept in the viewport.
///         fn menuLeft(x: Num) -> Str;
///         fn anchorLeft() -> Num;
///     }
/// }
///
/// let left = locksley::js! { @menuLeft(@anchorLeft()) };
/// assert_eq!(left.to_string(), "@menuLeft(@anchorLeft())");
/// ```
#[cfg(feature = "datastar")]
pub use locksley_macros::js_stubs;

/// Declares typed signals (feature `datastar`): `#[derive(Signals)]` on a struct with
/// named fields.
///
/// It generates a module named after the struct in snake case (`PageSignals` ->
/// `page_signals`) with one [`js::Signal`] constant per field, `Display` as the JSON
/// object, and [`datastar::Signals`]. `#[signals(patch)]` declares nothing and checks
/// each field against `signal::<field>` instead. Field types, attributes and rules:
/// <https://balduinlandolt.github.io/locksley/how-to/signals.html>.
#[cfg(feature = "datastar")]
pub use locksley_macros::Signals;

#[cfg(feature = "datastar")]
pub mod datastar;
mod escape;
#[cfg(feature = "datastar")]
pub mod js;
mod raw_text;

pub use raw_text::Trusted;
#[cfg(feature = "json")]
pub use raw_text::{Json, json};

/// An element id, for `#(..)` splices and the id-reference attributes ([`IdRef`],
/// [`IdRefList`]).
///
/// An `Id` is `Copy` and never allocates. It is a fixed id (a constant of [`ids!`], or
/// [`Id::new`] for an id built from data) or a member of an id family ([`id!`]).
/// `Display`, `Eq` and `Hash` go by the written text, so
/// `id!{task-(7)} == Id::new("task-7")`.
///
/// ```
/// use locksley::{Id, html};
///
/// mod id {
///     locksley::ids! { task-(i64) }
/// }
///
/// let note = format!("note-{}", 7);
/// let from_data = Id::new(&note);
/// let markup = html! {
///     li #task-(7) { "Seven" }
///     button aria-controls=(from_data) { "Open" }
///     button aria-controls=#task-(7) { "Task" }
/// };
/// assert_eq!(
///     markup.into_string(),
///     r#"<li id="task-7">Seven</li><button aria-controls="note-7">Open</button><button aria-controls="task-7">Task</button>"#,
/// );
/// assert_eq!(locksley::id!{task-(7)}, Id::new("task-7"));
/// ```
#[derive(Clone, Copy)]
pub struct Id<'a>(Repr<'a>);

/// The most holes an id family has (`locksley_syntax::names::MAX_HOLES`).
const MAX_HOLES: usize = 4;

#[derive(Clone, Copy)]
enum Repr<'a> {
    /// `Id::new` and the constants of `ids!`.
    Name(&'a str),
    /// A family: its literal pieces around the holes (one more than the parts), and one
    /// part per hole.
    Family {
        pieces: &'static [&'static str],
        parts: [Option<Part>; MAX_HOLES],
    },
}

use macro_private::{Part, PartRepr};

mod sealed {
    pub trait Sealed {}
}

/// The types of the holes of an id family: the integer types up to 64 bits and
/// `&'static str` keys. Sealed.
///
/// A key comes from the code, never from data: like [`Id::new`], an empty key or one with
/// ASCII whitespace panics when the id is made.
#[diagnostic::on_unimplemented(
    message = "id family parts are integers or `&'static str` keys, not `{Self}`",
    label = "not an id family part",
    note = "for an id built from data, use `Id::new(&s)`"
)]
pub trait IdPart: sealed::Sealed {
    #[doc(hidden)]
    fn id_part(&self) -> macro_private::Part;
}

macro_rules! signed_id_parts {
    ($($ty:ty)*) => {$(
        impl sealed::Sealed for $ty {}

        impl IdPart for $ty {
            fn id_part(&self) -> macro_private::Part {
                Part(PartRepr::Signed(*self as i64))
            }
        }
    )*};
}

macro_rules! unsigned_id_parts {
    ($($ty:ty)*) => {$(
        impl sealed::Sealed for $ty {}

        impl IdPart for $ty {
            fn id_part(&self) -> macro_private::Part {
                Part(PartRepr::Unsigned(*self as u64))
            }
        }
    )*};
}

signed_id_parts! { i8 i16 i32 i64 isize }
unsigned_id_parts! { u8 u16 u32 u64 usize }

impl sealed::Sealed for &'static str {}

impl IdPart for &'static str {
    fn id_part(&self) -> macro_private::Part {
        Part(PartRepr::Key(self))
    }
}

impl<'a> Id<'a> {
    /// Wraps a string as an id.
    ///
    /// # Panics
    ///
    /// If `name` is empty or contains ASCII whitespace (HTML ids cannot). In a `const`
    /// that is a compile error.
    pub const fn new(name: &'a str) -> Id<'a> {
        let bytes = name.as_bytes();
        if bytes.is_empty() {
            panic!("an id must not be empty");
        }
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i].is_ascii_whitespace() {
                panic!("an id must not contain whitespace");
            }
            i += 1;
        }
        Id(Repr::Name(name))
    }

    /// The text of a fixed id (`Id::new`, a constant of `ids!`), also in a `const`.
    const fn fixed(self) -> &'a str {
        match self.0 {
            Repr::Name(name) => name,
            Repr::Family { .. } => {
                panic!("a family id has no single string; write it with `Display`")
            }
        }
    }

    /// The text of a fixed id, `None` for a member of an id family.
    #[cfg(feature = "datastar")]
    pub(crate) fn name(&self) -> Option<&str> {
        match &self.0 {
            Repr::Name(name) => Some(name),
            Repr::Family { .. } => None,
        }
    }

    /// The pieces of the written id, in order.
    fn chunks(&self) -> Chunks<'_, 'a> {
        Chunks { id: self, index: 0 }
    }
}

/// A piece of a written id: a fixed text, or the decimal text of a number.
enum Chunk<'a> {
    Text(&'a str),
    /// The digits (and a sign) in `buf[start..]`.
    Number {
        buf: [u8; 20],
        start: usize,
    },
}

impl<'a> Chunk<'a> {
    fn as_bytes(&self) -> &[u8] {
        match self {
            Chunk::Text(text) => text.as_bytes(),
            Chunk::Number { buf, start } => &buf[*start..],
        }
    }

    fn as_str(&self) -> &str {
        match self {
            Chunk::Text(text) => text,
            // The bytes are ASCII digits and a sign, written by `number`.
            Chunk::Number { .. } => core::str::from_utf8(self.as_bytes()).unwrap_or_default(),
        }
    }

    /// The decimal text of a number (`i64::MIN` is 20 bytes).
    fn number(negative: bool, mut magnitude: u64) -> Chunk<'static> {
        let mut buf = [0u8; 20];
        let mut start = buf.len();
        loop {
            start -= 1;
            buf[start] = b'0' + (magnitude % 10) as u8;
            magnitude /= 10;
            if magnitude == 0 {
                break;
            }
        }
        if negative {
            start -= 1;
            buf[start] = b'-';
        }
        Chunk::Number { buf, start }
    }
}

/// The chunks of an id: its text, or for a family the pieces and the parts in turn.
struct Chunks<'i, 'a> {
    id: &'i Id<'a>,
    index: usize,
}

impl<'i> Iterator for Chunks<'i, '_> {
    type Item = Chunk<'i>;

    fn next(&mut self) -> Option<Chunk<'i>> {
        let index = self.index;
        match &self.id.0 {
            Repr::Name(name) => {
                self.index += 1;
                (index == 0).then_some(Chunk::Text(name))
            }
            Repr::Family { pieces, parts } => {
                if index >= 2 * pieces.len() - 1 {
                    return None;
                }
                self.index += 1;
                if index.is_multiple_of(2) {
                    return Some(Chunk::Text(pieces[index / 2]));
                }
                let part = parts[index / 2].expect("a family has a part for each hole");
                Some(match part.0 {
                    PartRepr::Signed(value) => Chunk::number(value < 0, value.unsigned_abs()),
                    PartRepr::Unsigned(value) => Chunk::number(false, value),
                    PartRepr::Key(key) => Chunk::Text(key),
                })
            }
        }
    }
}

impl PartialEq for Id<'_> {
    fn eq(&self, other: &Self) -> bool {
        if let (Repr::Name(a), Repr::Name(b)) = (&self.0, &other.0) {
            return a == b;
        }
        // Walk both ids chunk by chunk, comparing the overlap of the current chunks.
        let (mut a, mut b) = (self.chunks(), other.chunks());
        let (mut ca, mut cb) = (a.next(), b.next());
        let (mut ia, mut ib) = (0, 0);
        loop {
            while ca
                .as_ref()
                .is_some_and(|chunk| ia >= chunk.as_bytes().len())
            {
                (ca, ia) = (a.next(), 0);
            }
            while cb
                .as_ref()
                .is_some_and(|chunk| ib >= chunk.as_bytes().len())
            {
                (cb, ib) = (b.next(), 0);
            }
            let (Some(x), Some(y)) = (&ca, &cb) else {
                return ca.is_none() && cb.is_none();
            };
            let (x, y) = (&x.as_bytes()[ia..], &y.as_bytes()[ib..]);
            let n = x.len().min(y.len());
            if x[..n] != y[..n] {
                return false;
            }
            (ia, ib) = (ia + n, ib + n);
        }
    }
}

impl Eq for Id<'_> {}

impl core::hash::Hash for Id<'_> {
    /// Hashes the written text byte by byte, so a fixed id and a family member that write
    /// the same text hash alike (any `Hasher`, whatever its chunking).
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        for chunk in self.chunks() {
            for &byte in chunk.as_bytes() {
                state.write_u8(byte);
            }
        }
        state.write_u8(0xff);
    }
}

impl fmt::Debug for Id<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Repr::Name(name) => write!(f, "Id({name:?})"),
            Repr::Family { .. } => write!(f, "Id({:?})", self.to_string()),
        }
    }
}

impl ToHtml for Id<'_> {
    fn append_html_to(&self, output: &mut Output) {
        for chunk in self.chunks() {
            output.push_text(chunk.as_str());
        }
    }
}

impl Display for Id<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for chunk in self.chunks() {
            f.write_str(chunk.as_str())?;
        }
        Ok(())
    }
}

/// Values that a single-id id-reference attribute (`for=(..)`, `popovertarget=[..]`,
/// ...) accepts: an [`Id`] or a reference to one, never a free string. Sealed.
///
/// The attributes: <https://balduinlandolt.github.io/locksley/reference/classes-and-ids.html>.
#[diagnostic::on_unimplemented(
    message = "id-reference attributes take an `Id`, not `{Self}`",
    label = "not an `Id`",
    note = "write `attr=#name` for a declared id (`locksley::ids!`), or pass an `Id` (`Id::new(&s)` for a computed one)"
)]
pub trait IdRef: ToHtml + id_ref_sealed::Sealed {}

mod id_ref_sealed {
    use super::Id;

    // An app impl could render markup into the attribute: `IdRef` values render
    // through `ToHtml`.
    pub trait Sealed {}
    impl Sealed for Id<'_> {}
    impl Sealed for &Id<'_> {}
    impl Sealed for &&Id<'_> {}
}

impl IdRef for Id<'_> {}

// Explicit impls rather than a blanket `impl<T: IdRef> IdRef for &T`, so a rejected
// value is named as written (`&str`, not `str`).
impl IdRef for &Id<'_> {}

impl IdRef for &&Id<'_> {}

/// Values that a list-valued id-reference attribute (`aria-labelledby=(..)`,
/// `headers=[..]`, ...) accepts: one [`Id`] or a list of them, never free strings.
///
/// The ids render in order, separated by one space; an empty list omits the attribute.
/// Iterators are not accepted: collect them into a `Vec` first. The rules:
/// <https://balduinlandolt.github.io/locksley/reference/classes-and-ids.html#lists-of-ids>.
///
/// ```
/// use locksley::{Id, html};
///
/// let row = format!("row-{}", 3);
/// let headers = [Id::new("col-title"), Id::new(&row)];
/// let none: Vec<Id> = Vec::new();
/// let markup = html! { td headers=(headers) { "x" } td headers=(&none) { "y" } };
/// assert_eq!(
///     markup.into_string(),
///     r#"<td headers="col-title row-3">x</td><td>y</td>"#,
/// );
/// ```
#[diagnostic::on_unimplemented(
    message = "list-valued id-reference attributes take ids, not `{Self}`",
    label = "not an `Id` or a list of `Id`s",
    note = "write `attr=(#a #b)` for declared ids, or pass an `Id`, `[Id; N]`, `&[Id]` or `Vec<Id>` (`Id::new(&s)` for a computed id)"
)]
pub trait IdRefList {
    /// The ids, in order.
    fn ids(&self) -> &[Id<'_>];
}

// Explicit impls rather than a blanket impl for references, as for `IdRef`: a rejected
// value is named as written.
impl IdRefList for Id<'_> {
    fn ids(&self) -> &[Id<'_>] {
        core::slice::from_ref(self)
    }
}

impl IdRefList for &Id<'_> {
    fn ids(&self) -> &[Id<'_>] {
        core::slice::from_ref(*self)
    }
}

impl IdRefList for &&Id<'_> {
    fn ids(&self) -> &[Id<'_>] {
        core::slice::from_ref(**self)
    }
}

impl<const N: usize> IdRefList for [Id<'_>; N] {
    fn ids(&self) -> &[Id<'_>] {
        self
    }
}

impl<const N: usize> IdRefList for &[Id<'_>; N] {
    fn ids(&self) -> &[Id<'_>] {
        *self
    }
}

impl IdRefList for &[Id<'_>] {
    fn ids(&self) -> &[Id<'_>] {
        self
    }
}

impl IdRefList for Vec<Id<'_>> {
    fn ids(&self) -> &[Id<'_>] {
        self
    }
}

impl IdRefList for &Vec<Id<'_>> {
    fn ids(&self) -> &[Id<'_>] {
        self
    }
}

/// Captures rendered HTML output.
///
/// This wraps a `String` buffer and ensures that data written to it is HTML
/// escaped.
///
/// There's no public way to create an `Output` directly. Instead, use the
/// [`html!`] macro, which creates one internally.
pub struct Output {
    buffer: String,
}

impl Output {
    /// Appends a value to the `Output`, escaping it for HTML.
    pub fn push(&mut self, value: impl ToHtml) {
        value.append_html_to(self);
    }

    /// Appends a string to the `Output`, escaping it for HTML.
    ///
    /// This is private as users can call [`Output::push`] instead.
    fn push_text(&mut self, s: &str) {
        escape::escape_to_string(s, &mut self.buffer);
    }

    /// Appends a string to the `Output` without escaping it.
    ///
    /// It's recommended to add an `// XSS-SAFETY:` comment that explains why
    /// the string is safe to insert without escaping.
    ///
    /// # Example
    ///
    /// ```
    /// use locksley::Output;
    ///
    /// fn hello(output: &mut Output) {
    ///     // XSS-SAFETY: This string is hardcoded and does not contain any user input.
    ///     output.push_already_escaped("<p>Hello, Pinkie Pie.</p>");
    /// }
    /// ```
    pub fn push_already_escaped(&mut self, s: &str) {
        self.buffer.push_str(s);
    }
}

impl fmt::Write for Output {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.push_text(s);
        Ok(())
    }
}

/// Represents a type that can be rendered to HTML.
///
/// # Example
///
/// ```rust
/// use locksley::{Output, ToHtml, html};
///
/// /// Provides a shorthand for linking to a CSS stylesheet.
/// pub struct Stylesheet(&'static str);
///
/// impl ToHtml for Stylesheet {
///     fn append_html_to(&self, output: &mut Output) {
///         output.push(html! {
///             link rel="stylesheet" type="text/css" "href"=(self.0);
///         });
///     }
/// }
/// ```
pub trait ToHtml {
    /// Appends an HTML representation of `self` to the given buffer.
    fn append_html_to(&self, output: &mut Output);

    /// Renders `self` to HTML.
    fn to_html(&self) -> Html {
        let mut output = Output {
            buffer: String::new(),
        };
        self.append_html_to(&mut output);
        // XSS-SAFETY: `Output` ensures that all data written to it is escaped for HTML.
        Html::from_already_escaped(output.buffer)
    }

    /// Renders `self` to HTML, reusing the storage from the given buffer.
    ///
    /// Any existing data in the buffer is discarded; only the capacity is
    /// preserved. This is useful for reusing a buffer across multiple
    /// renderings to reduce allocations.
    ///
    /// **This is a niche method.** If you don't need the flexibility, use
    /// [`ToHtml::to_html`] instead.
    fn to_html_with_buffer(&self, mut buffer: String) -> Html {
        buffer.clear();
        let mut output = Output { buffer };
        self.append_html_to(&mut output);
        // XSS-SAFETY: `Output` ensures that all data written to it is escaped for HTML.
        Html::from_already_escaped(output.buffer)
    }
}

impl ToHtml for str {
    fn append_html_to(&self, output: &mut Output) {
        output.push_text(self);
    }
}

impl ToHtml for String {
    fn append_html_to(&self, output: &mut Output) {
        output.push_text(self);
    }
}

impl ToHtml for Cow<'_, str> {
    fn append_html_to(&self, output: &mut Output) {
        output.push_text(self);
    }
}

impl ToHtml for Arguments<'_> {
    fn append_html_to(&self, output: &mut Output) {
        let _ = output.write_fmt(*self);
    }
}

impl<T: ToHtml + ?Sized> ToHtml for &T {
    fn append_html_to(&self, output: &mut Output) {
        T::append_html_to(self, output);
    }
}

impl<T: ToHtml + ?Sized> ToHtml for &mut T {
    fn append_html_to(&self, output: &mut Output) {
        T::append_html_to(self, output);
    }
}

impl<T: ToHtml + ?Sized> ToHtml for Box<T> {
    fn append_html_to(&self, output: &mut Output) {
        T::append_html_to(self, output);
    }
}

#[cfg(target_has_atomic = "ptr")]
impl<T: ToHtml + ?Sized> ToHtml for alloc::sync::Arc<T> {
    fn append_html_to(&self, output: &mut Output) {
        T::append_html_to(self, output);
    }
}

macro_rules! impl_to_html_with_display {
    ($($ty:ty)*) => {
        $(
            impl ToHtml for $ty {
                fn append_html_to(&self, output: &mut Output) {
                    format_args!("{self}").append_html_to(output);
                }
            }
        )*
    };
}

impl_to_html_with_display! {
    char f32 f64
}

macro_rules! impl_to_html_with_itoa {
    ($($ty:ty)*) => {
        $(
            impl ToHtml for $ty {
                fn append_html_to(&self, output: &mut Output) {
                    // XSS-SAFETY: `itoa` is guaranteed to produce ASCII digits
                    // and hyphens which do not need escaping.
                    output.push_already_escaped(itoa::Buffer::new().format(*self));
                }
            }
        )*
    };
}

impl_to_html_with_itoa! {
    i8 i16 i32 i64 i128 isize
    u8 u16 u32 u64 u128 usize
}

/// Renders a value using its [`Display`] impl.
///
/// # Example
///
/// ```rust
/// use locksley::{ToHtml, html};
/// use std::net::Ipv4Addr;
///
/// let ip_address = Ipv4Addr::new(127, 0, 0, 1);
///
/// let html = html! {
///     "My IP address is: "
///     (locksley::display(ip_address))
/// };
///
/// assert_eq!(html.into_string(), "My IP address is: 127.0.0.1");
/// ```
pub fn display(value: impl Display) -> impl ToHtml {
    struct DisplayWrapper<T>(T);

    impl<T: Display> ToHtml for DisplayWrapper<T> {
        fn append_html_to(&self, output: &mut Output) {
            format_args!("{0}", self.0).append_html_to(output);
        }
    }

    DisplayWrapper(value)
}

/// A block of rendered HTML.
#[derive(Debug, Clone)]
pub struct Html {
    inner: Cow<'static, str>,
}

impl ToHtml for Html {
    fn append_html_to(&self, output: &mut Output) {
        // XSS-SAFETY: `Html` already contains valid HTML.
        output.push_already_escaped(self.inner.as_ref());
    }
}

impl Html {
    /// Creates a new `Html` from a constant string that is already escaped.
    ///
    /// (While it's possible to use this function with a non-constant leaked
    /// string, it's not recommended. Use [`Html::from_already_escaped`]
    /// instead.)
    ///
    /// # Example
    ///
    /// ```
    /// use locksley::Html;
    /// let html = Html::from_already_escaped_const("<script>myAnalytics();</script>");
    /// ```
    pub const fn from_already_escaped_const(s: &'static str) -> Self {
        Html {
            inner: Cow::Borrowed(s),
        }
    }

    /// Creates a new `Html` from a string that is already escaped.
    ///
    /// It's recommended to add an `// XSS-SAFETY:` comment that explains why
    /// the string is safe to insert without escaping.
    ///
    /// # Example
    ///
    /// ```
    /// use locksley::Html;
    ///
    /// fn render_markdown(s: &str) -> String { s.into() }
    ///
    /// let admin_blog_post = "# Hello, world!";
    /// // XSS-SAFETY: The Markdown is written by a trusted admin and is not user input.
    /// let html = Html::from_already_escaped(render_markdown(admin_blog_post));
    /// ```
    pub fn from_already_escaped(s: String) -> Self {
        Html {
            inner: Cow::Owned(s),
        }
    }

    /// Converts the inner value to a string.
    pub fn into_string(self) -> String {
        self.inner.into()
    }
}

impl From<Html> for String {
    fn from(value: Html) -> String {
        value.into_string()
    }
}

impl Default for Html {
    fn default() -> Self {
        Self {
            inner: Cow::Borrowed(""),
        }
    }
}

/// The literal string `<!DOCTYPE html>`.
///
/// # Example
///
/// A minimal web page:
///
/// ```rust
/// use locksley::{DOCTYPE, html};
///
/// let markup = html! {
///     (DOCTYPE)
///     html {
///         head {
///             meta charset="utf-8";
///             title { "Test page" }
///         }
///         body {
///             p { "Hello, world!" }
///         }
///     }
/// };
/// ```
pub const DOCTYPE: Html = Html::from_already_escaped_const("<!DOCTYPE html>");

/// Represents an HTML fragment that hasn't been rendered yet.
pub struct HtmlLazy<F> {
    action: F,
}

impl<F: Fn(&mut Output)> ToHtml for HtmlLazy<F> {
    fn append_html_to(&self, output: &mut Output) {
        (self.action)(output);
    }
}

#[cfg(feature = "axum")]
mod axum_support {
    use crate::Html;
    use axum_core::response::{IntoResponse, Response};
    use http::{HeaderValue, header};

    impl IntoResponse for Html {
        fn into_response(self) -> Response {
            let headers = [(
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/html; charset=utf-8"),
            )];
            (headers, self.into_string()).into_response()
        }
    }
}

/// The bridge to Maud 0.28 (feature `maud`): each kind of template splices the other, and
/// `From` converts between the two `Html` types, without escaping again.
///
/// `maud::Html` has no way to borrow its text, so splicing one into a Locksley template
/// copies it once.
#[cfg(feature = "maud")]
mod maud_support {
    use crate::{Html, HtmlLazy, Output, ToHtml};

    impl ToHtml for maud::Html {
        fn append_html_to(&self, output: &mut Output) {
            // XSS-SAFETY: a `maud::Html` holds HTML that Maud has already escaped.
            output.push_already_escaped(&maud::ToHtml::to_html(self).into_string());
        }
    }

    impl maud::ToHtml for Html {
        fn append_html_to(&self, output: &mut maud::Output) {
            // XSS-SAFETY: an `Html` holds HTML that Locksley has already escaped.
            output.push_already_escaped(&self.inner);
        }
    }

    impl<F: Fn(&mut Output)> maud::ToHtml for HtmlLazy<F> {
        fn append_html_to(&self, output: &mut maud::Output) {
            maud::ToHtml::append_html_to(&ToHtml::to_html(self), output);
        }
    }

    impl From<Html> for maud::Html {
        fn from(value: Html) -> maud::Html {
            // XSS-SAFETY: as above, the text is already escaped.
            maud::Html::from_already_escaped(value.into_string())
        }
    }

    impl From<maud::Html> for Html {
        fn from(value: maud::Html) -> Html {
            // XSS-SAFETY: as above, the text is already escaped.
            Html::from_already_escaped(value.into_string())
        }
    }
}

#[doc(hidden)]
pub mod macro_private {
    use crate::{Html, HtmlLazy, Id, IdRef, IdRefList, MAX_HOLES, Output, Repr, ToHtml, display};
    use alloc::string::String;
    use core::fmt::Display;

    pub use crate::raw_text::{RawTextElement, RawTextValue, Script, Style, raw_text};

    pub fn output_new(capacity: usize) -> Output {
        Output {
            buffer: String::with_capacity(capacity),
        }
    }

    pub fn output_finish(output: Output) -> Html {
        // XSS-SAFETY: `Output` ensures that all data written to it is escaped for HTML.
        Html::from_already_escaped(output.buffer)
    }

    pub fn html_lazy_new<F: Fn(&mut Output)>(action: F) -> HtmlLazy<F> {
        HtmlLazy { action }
    }

    /// A part of an id family: an integer or a key. Opaque; made only through `IdPart`.
    #[derive(Clone, Copy)]
    pub struct Part(pub(crate) PartRepr);

    #[derive(Clone, Copy)]
    pub(crate) enum PartRepr {
        Signed(i64),
        Unsigned(u64),
        Key(&'static str),
    }

    /// The id of a family: the literal `pieces` around the holes and one part per hole.
    ///
    /// `id!{user-(7)-access}` is `["user-", "-access"]` and `[7]`.
    ///
    /// # Panics
    ///
    /// If a key part is empty or has ASCII whitespace, like `Id::new`.
    pub fn id_family(pieces: &'static [&'static str], parts: &[Part]) -> Id<'static> {
        assert!(
            parts.len() <= MAX_HOLES && pieces.len() == parts.len() + 1,
            "an id family has a piece around each of its (at most {MAX_HOLES}) holes"
        );
        let mut stored = [None; MAX_HOLES];
        for (slot, part) in stored.iter_mut().zip(parts) {
            if let PartRepr::Key(key) = part.0 {
                assert!(!key.is_empty(), "an id family key must not be empty");
                assert!(
                    !key.bytes().any(|byte| byte.is_ascii_whitespace()),
                    "an id family key must not contain whitespace"
                );
            }
            *slot = Some(*part);
        }
        Id(Repr::Family {
            pieces,
            parts: stored,
        })
    }

    /// The value of `id!` where its input was reported as an error: a placeholder, so the
    /// error is the only one.
    pub fn id_error() -> Id<'static> {
        Id::new("error")
    }

    /// What the function of an id family returns: an [`Id`]. Sealed.
    #[diagnostic::on_unimplemented(
        message = "an id family's function must return an `Id`, not `{Self}`",
        label = "not an `Id`",
        note = "declare families with `locksley::ids!`"
    )]
    pub trait FamilyId: family_sealed::Sealed {}

    mod family_sealed {
        use super::Id;

        // The family's result renders through `ToHtml`: an app impl could render markup.
        pub trait Sealed {}
        impl Sealed for Id<'_> {}
    }

    impl FamilyId for Id<'_> {}

    /// Passes a family call's result through, bound by [`FamilyId`].
    pub fn family_id<T: FamilyId>(value: T) -> T {
        value
    }

    /// The values an element's `#(expr)` accepts.
    #[diagnostic::on_unimplemented(
        message = "with the feature `strict-values`, `#(..)` takes an `Id`, not `{Self}`",
        label = "not an `Id`",
        note = "write a family (`#task-(x)`, declared in `locksley::ids!`) or a declared id (`#name`), or use `Id::new(&s)` for an id from data; e.g. `div #task-(task.id) {{}}`"
    )]
    pub trait IdValue {}

    #[cfg(not(feature = "strict-values"))]
    impl<T: ?Sized> IdValue for T {}

    #[cfg(feature = "strict-values")]
    impl IdValue for Id<'_> {}

    #[cfg(feature = "strict-values")]
    impl<T: IdValue + ?Sized> IdValue for &T {}

    /// An element's `#(expr)` value, as written; the bound is [`IdValue`].
    pub fn id_value<T: IdValue + ?Sized>(value: &T) -> &T {
        value
    }

    /// Implemented for `()` without the feature `strict-values`: the block form
    /// `#{ .. }` of an element's id is not allowed with it.
    #[diagnostic::on_unimplemented(
        message = "with the feature `strict-values`, an element id is not written as a block `#{{ .. }}`",
        label = "not allowed with `strict-values`",
        note = "write a family, e.g. `div #task-(task.id) {{}}` (declared in `locksley::ids!`), or `#(Id::new(&s))` for an id from data; without `strict-values` the block form stays allowed"
    )]
    pub trait IdBlock {}

    #[cfg(not(feature = "strict-values"))]
    impl IdBlock for () {}

    /// Marks the block form of an element's id; the bound is [`IdBlock`].
    pub fn id_block<T: IdBlock>(_marker: T) {}

    /// The value of an id-reference attribute; the bound reports anything but an `Id`
    /// (or a reference to one). Takes the value as written, so the error names its type
    /// (`&str` for a string).
    pub fn id_ref<T: IdRef>(value: T) -> T {
        value
    }

    /// The value of a list-valued id-reference attribute, or nothing for an empty list.
    ///
    /// Writes `prefix` (the escaped ` name="`), the escaped ids separated by spaces and
    /// the closing `"`. `T` is the type as written (the macro passes `&(expr)`, so nothing
    /// is moved).
    // `?Sized` is not needed by any implementor: it keeps an unsized value such as
    // `(*slice)` to the one `IdRefList` error instead of adding a second "size cannot be
    // known" error.
    pub fn id_ref_list<T: IdRefList + ?Sized>(output: &mut Output, prefix: &str, list: &T) {
        let ids = list.ids();
        if ids.is_empty() {
            return;
        }
        output.push_already_escaped(prefix);
        for (index, id) in ids.iter().enumerate() {
            if index > 0 {
                output.push_already_escaped(" ");
            }
            id.append_html_to(output);
        }
        output.push_already_escaped("\"");
    }

    /// The values a named attribute's splice accepts: any `Display` (`Html` has none).
    #[diagnostic::on_unimplemented(
        message = "attribute values are text: `{Self}` is markup or has no `Display`",
        label = "not text",
        note = "an attribute value is escaped text; splice a `String`, a number or an `Id`, or implement `Display` for the type. Markup (`Html`) cannot go into an attribute value"
    )]
    pub trait AttributeValue: Display {}

    impl<T: Display + ?Sized> AttributeValue for T {}

    /// Writes a spliced attribute value, escaped.
    pub fn attr_text<T: AttributeValue + ?Sized>(output: &mut Output, value: &T) {
        display(value).append_html_to(output);
    }

    /// The replacement for a rendered URL whose scheme is rejected.
    pub const URL_REJECTED: &str = "about:invalid#locksley";

    /// Whether `text` is a URL a URL attribute accepts.
    // Checking the escaped text gives the verdict of the raw text: escaping only touches
    // `&`, `<`, `>` and `"`, none of which is a scheme character or a delimiter.
    //
    // KEEP IN SYNC with `locksley_syntax::url::is_allowed_url` (the compile-time copy for
    // literals; this crate never depends on `locksley-syntax`). Both run the cases of
    // `syntax/tests/data/url_cases.rs`.
    pub fn url_allowed(text: &str) -> bool {
        let bytes = text.as_bytes();
        if bytes
            .first()
            .is_some_and(|byte| byte.is_ascii_whitespace() || byte.is_ascii_control())
        {
            return false;
        }
        let end = bytes
            .iter()
            .position(|byte| matches!(byte, b':' | b'/' | b'?' | b'#'))
            .unwrap_or(bytes.len());
        if bytes.get(end) != Some(&b':') {
            return true;
        }
        let scheme = &bytes[..end];
        if scheme
            .iter()
            .any(|byte| byte.is_ascii_whitespace() || byte.is_ascii_control())
        {
            return false;
        }
        let is_scheme = scheme.first().is_some_and(u8::is_ascii_alphabetic)
            && scheme
                .iter()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'.' | b'-'));
        !is_scheme
            || [&b"http"[..], b"https", b"mailto", b"tel"]
                .iter()
                .any(|allowed| scheme.eq_ignore_ascii_case(allowed))
    }

    /// The values a URL attribute's splice accepts.
    #[diagnostic::on_unimplemented(
        message = "with the feature `strict-values`, a URL attribute takes a literal or a typed route, not `{Self}`",
        label = "not a typed route",
        note = "write a string literal, or a typed route (`locksley::js::Route`, feature `datastar`); a value you trust: quote the name, `\"href\"=(..)` (unchecked)",
        note = "`&R` and `&&R` of a route `R` are taken too; dereference any other pointer to one: `(*r)`"
    )]
    pub trait UrlValue {}

    #[cfg(not(feature = "strict-values"))]
    impl<T: ?Sized> UrlValue for T {}

    #[cfg(all(feature = "strict-values", feature = "datastar"))]
    impl<T: crate::js::Route + ?Sized> UrlValue for T {}

    /// Implemented for `()` only without `strict-values`.
    #[diagnostic::on_unimplemented(
        message = "with the feature `strict-values`, a URL attribute is not written as a block `{{ .. }}`",
        label = "not allowed with `strict-values`",
        note = "write a string literal or a typed route; a value you trust: quote the name, `\"href\"={{ .. }}` (unchecked)"
    )]
    pub trait UrlBlock {}

    #[cfg(not(feature = "strict-values"))]
    impl UrlBlock for () {}

    /// Marks the block value of a URL attribute, bound by [`UrlBlock`].
    pub fn url_block<T: UrlBlock>(_marker: T) {}

    /// The value `T` of a URL attribute or of a `js!` backend action, as written.
    pub struct Written<'a, T: ?Sized>(&'a T);

    /// One step of [`look_through`], tried before the step it holds.
    pub struct Step<S>(S);

    impl<S> core::ops::Deref for Step<S> {
        type Target = S;

        fn deref(&self) -> &S {
            &self.0
        }
    }

    /// Finds the route in a value: the value itself, or what is behind one or two references.
    ///
    /// The methods of `UrlOrWritten` and `RouteOrWritten` return it, or the value as
    /// written when there is no route, so the caller's bound reports the type the template
    /// has.
    // `impl Route for &T` would overlap with the `TypedPath` impl, so method resolution
    // does it: a call takes the first step (outermost first, through `Deref`) whose bound
    // holds. A reference that is a `Route` itself is taken as written. The methods are a
    // trait's, not inherent: rustc lists every inherent method of the same name in the
    // error for a type it infers only after the call.
    pub fn look_through<T: ?Sized>(value: &T) -> Step<Step<Step<Written<'_, T>>>> {
        Step(Step(Step(Written(value))))
    }

    /// The method of [`look_through`] for a URL attribute.
    pub trait UrlOrWritten<'a> {
        type Value: ?Sized;

        fn url_or_written(&self) -> &'a Self::Value;
    }

    impl<'a, T: UrlValue + ?Sized> UrlOrWritten<'a> for Step<Step<Step<Written<'a, T>>>> {
        type Value = T;

        fn url_or_written(&self) -> &'a T {
            self.0.0.0.0
        }
    }

    impl<'a, T: UrlValue + ?Sized> UrlOrWritten<'a> for Step<Step<Written<'a, &T>>> {
        type Value = T;

        fn url_or_written(&self) -> &'a T {
            self.0.0.0
        }
    }

    impl<'a, T: UrlValue + ?Sized> UrlOrWritten<'a> for Step<Written<'a, &&T>> {
        type Value = T;

        fn url_or_written(&self) -> &'a T {
            self.0.0
        }
    }

    impl<'a, T: ?Sized> UrlOrWritten<'a> for Written<'a, T> {
        type Value = T;

        fn url_or_written(&self) -> &'a T {
            self.0
        }
    }

    /// The method of [`look_through`] for a `js!` backend action.
    #[cfg(feature = "datastar")]
    pub trait RouteOrWritten<'a> {
        type Value: ?Sized;

        fn route_or_written(&self) -> &'a Self::Value;
    }

    #[cfg(feature = "datastar")]
    impl<'a, T: crate::js::Route + ?Sized> RouteOrWritten<'a> for Step<Step<Step<Written<'a, T>>>> {
        type Value = T;

        fn route_or_written(&self) -> &'a T {
            self.0.0.0.0
        }
    }

    #[cfg(feature = "datastar")]
    impl<'a, T: crate::js::Route + ?Sized> RouteOrWritten<'a> for Step<Step<Written<'a, &T>>> {
        type Value = T;

        fn route_or_written(&self) -> &'a T {
            self.0.0.0
        }
    }

    #[cfg(feature = "datastar")]
    impl<'a, T: crate::js::Route + ?Sized> RouteOrWritten<'a> for Step<Written<'a, &&T>> {
        type Value = T;

        fn route_or_written(&self) -> &'a T {
            self.0.0
        }
    }

    #[cfg(feature = "datastar")]
    impl<'a, T: ?Sized> RouteOrWritten<'a> for Written<'a, T> {
        type Value = T;

        fn route_or_written(&self) -> &'a T {
            self.0
        }
    }

    /// Writes a spliced URL attribute value, escaped and scheme-checked.
    pub fn url_value<T: UrlValue + AttributeValue + ?Sized>(output: &mut Output, value: &T) {
        let start = url_start(output);
        display(value).append_html_to(output);
        url_end(output, start);
    }

    /// The start of what is checked after writing it, for [`url_end`], [`srcdoc_end`] and
    /// [`keep_leading_newline`].
    pub fn url_start(output: &Output) -> usize {
        output.buffer.len()
    }

    /// Replaces what was written since `start` with [`URL_REJECTED`] if its scheme is rejected.
    pub fn url_end(output: &mut Output, start: usize) {
        if !url_allowed(&output.buffer[start..]) {
            output.buffer.truncate(start);
            output.buffer.push_str(URL_REJECTED);
        }
    }

    /// Escapes what was written since `start` once more, for `srcdoc`.
    pub fn srcdoc_end(output: &mut Output, start: usize) {
        let body = output.buffer.split_off(start);
        crate::escape::escape_to_string(&body, &mut output.buffer);
    }

    /// Inserts a newline at `start` if what follows it starts with a line break: the HTML
    /// parser drops the first one.
    // KEEP IN SYNC with `Builder::before_text` in `macros/src/generate.rs`, the compile-time
    // copy for literals.
    pub fn keep_leading_newline(output: &mut Output, start: usize) {
        if matches!(output.buffer.as_bytes().get(start), Some(b'\n' | b'\r')) {
            output.buffer.insert(start, '\n');
        }
    }

    /// The value of a Datastar expression attribute (`data-on:click=(..)`, ...), escaped.
    ///
    /// `T` is the type as written (the macro passes `&(expr)`, so nothing is moved).
    #[cfg(feature = "datastar")]
    pub fn datastar_expression<T: crate::datastar::Expression + ?Sized>(
        output: &mut Output,
        value: &T,
    ) {
        display(value).append_html_to(output);
    }

    /// The value of `data-bind`, `data-indicator` and `data-ref`, as
    /// [`datastar_expression`] for a `SignalName`.
    #[cfg(feature = "datastar")]
    pub fn datastar_signal_name<T: crate::datastar::SignalName + ?Sized>(
        output: &mut Output,
        value: &T,
    ) {
        display(value).append_html_to(output);
    }

    /// The value of `data-signals` without a key, as [`datastar_expression`] for
    /// `Signals`.
    #[cfg(feature = "datastar")]
    pub fn datastar_signals<T: crate::datastar::Signals + ?Sized>(output: &mut Output, value: &T) {
        display(value).append_html_to(output);
    }

    /// The value of the attributes that run code (`data-on:*`, `data-init`, ...): a
    /// `js!` value of any kind, written escaped.
    #[cfg(feature = "datastar")]
    pub fn datastar_statement<T: crate::datastar::StatementValue + ?Sized>(
        output: &mut Output,
        value: &T,
    ) {
        value.write_value(output);
    }

    /// The value of `data-show` and `data-class:*`: a `Bool`.
    #[cfg(feature = "datastar")]
    pub fn datastar_condition<T: crate::datastar::ConditionValue + ?Sized>(
        output: &mut Output,
        value: &T,
    ) {
        value.write_value(output);
    }

    /// The value of `data-text` and `data-style:*`: a `Str` or a `Num`.
    #[cfg(feature = "datastar")]
    pub fn datastar_text_value<T: crate::datastar::TextValue + ?Sized>(
        output: &mut Output,
        value: &T,
    ) {
        value.write_value(output);
    }

    /// The value of `data-attr:*`, `data-computed:*` and `data-signals:*`: any value.
    #[cfg(feature = "datastar")]
    pub fn datastar_attr_value<T: crate::datastar::AttrValue + ?Sized>(
        output: &mut Output,
        value: &T,
    ) {
        value.write_value(output);
    }

    /// The value of `data-json-signals` and `data-on-signal-patch-filter`: a `Filter`.
    #[cfg(feature = "datastar")]
    pub fn datastar_filter<T: crate::datastar::FilterValue + ?Sized>(
        output: &mut Output,
        value: &T,
    ) {
        value.write_value(output);
    }

    /// The value of `data-attr:aria-*` for the boolean ARIA states: a `Bool` renders as
    /// `String(..)`.
    #[cfg(feature = "datastar")]
    pub fn datastar_aria<T: crate::datastar::AriaValue + ?Sized>(output: &mut Output, value: &T) {
        value.write_value(output);
    }

    /// Checks that a signal constant has the name written in the template
    /// (`data-bind=$name`). Evaluated in a `const _` item.
    #[cfg(feature = "datastar")]
    pub const fn check_signal<K>(signal: &crate::js::Signal<K>, name: &str) {
        if !str_eq(signal.name(), name) {
            panic!(
                "the value of this signal constant differs from its name; declare signals with `derive(Signals)`"
            );
        }
    }

    /// The value of `data-nonce` and `data-preserve-attr`: any `Display` value, written
    /// escaped. Not `ToHtml`, so an `Html` value cannot write unescaped markup into the
    /// attribute.
    #[cfg(feature = "datastar")]
    pub fn datastar_text<T: Display + ?Sized>(output: &mut Output, value: &T) {
        display(value).append_html_to(output);
    }

    const fn str_eq(a: &str, b: &str) -> bool {
        let (a, b) = (a.as_bytes(), b.as_bytes());
        if a.len() != b.len() {
            return false;
        }
        let mut i = 0;
        while i < a.len() {
            if a[i] != b[i] {
                return false;
            }
            i += 1;
        }
        true
    }

    /// Checks that a class constant holds the class name written in the template.
    /// Evaluated in a `const _` item, so a mismatch is a compile error.
    pub const fn check_class(value: &str, name: &str) {
        if !str_eq(value, name) {
            panic!(
                "the value of this `class` constant differs from the class name in the \
                 template; regenerate the `class` module (`class::LIST_PANE` must be \
                 \"list-pane\")"
            );
        }
    }

    /// Checks that an id constant holds the id written in the template. Evaluated in a
    /// `const _` item, so a mismatch is a compile error.
    pub const fn check_id(value: Id<'static>, name: &str) {
        if !str_eq(value.fixed(), name) {
            panic!(
                "the value of this `id` constant differs from the id in the template; \
                 declare ids with `locksley::ids!` (`id::PAGE_TITLE` must be \
                 `Id::new(\"page-title\")`)"
            );
        }
    }

    /// Writes a splice in an element body through the first of these its type has: Locksley's
    /// `ToHtml`, Maud's (feature `maud`), `Display`.
    // The template's expression is in the scope of the `use`, so the `use` names nothing: a
    // name would shadow the app's.
    #[doc(hidden)]
    #[macro_export]
    macro_rules! render_to {
        ($x:expr, $buffer:expr) => {{
            use $crate::macro_private::RenderSplice as _;
            (&&&$crate::macro_private::Splice($x)).render_splice($buffer)
        }};
    }

    pub use render_to;

    /// A spliced value, as written.
    pub struct Splice<T>(pub T);

    /// The method of [`render_to!`]. A call on `&&&Splice<T>` takes the impl with the most
    /// references whose bound holds.
    pub trait RenderSplice {
        fn render_splice(&self, output: &mut Output);
    }

    impl<T: ToHtml> RenderSplice for &&Splice<T> {
        fn render_splice(&self, output: &mut Output) {
            self.0.append_html_to(output);
        }
    }

    #[cfg(feature = "maud")]
    impl<T: maud::ToHtml> RenderSplice for &Splice<T> {
        fn render_splice(&self, output: &mut Output) {
            // `T` is a reference (`html!` passes `&(expr)`), so this calls the type's
            // `append_html_to`, as Maud's `html!` does, and never a `to_html` of its own.
            // XSS-SAFETY: a `maud::Html` holds HTML that Maud has already escaped.
            output.push_already_escaped(&maud::ToHtml::to_html(&self.0).into_string());
        }
    }

    impl<T: Display> RenderSplice for Splice<T> {
        fn render_splice(&self, output: &mut Output) {
            display(&self.0).append_html_to(output);
        }
    }
}
