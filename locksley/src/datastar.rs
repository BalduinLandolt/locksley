//! Datastar values (feature `datastar`, Datastar 1.0.5): the traits a `data-*`
//! attribute's value goes through.
//!
//! Which attribute takes which trait:
//! <https://balduinlandolt.github.io/locksley/reference/datastar.html#values>.

use core::fmt::Display;

use crate::{
    Output,
    js::{Any, Bool, Filter, Js, Num, Stmts, Str},
};

/// The Datastar version `data-*` attributes are checked against.
///
/// An app compares it in a test with the bundle it serves, whose first line names its
/// version:
///
/// ```no_run
/// let bundle = std::fs::read_to_string("static/js/datastar.js").unwrap();
/// let expected = format!("// Datastar v{}", locksley::datastar::VERSION);
/// assert_eq!(bundle.lines().next(), Some(expected.as_str()));
/// ```
pub const VERSION: &str = locksley_macros::datastar_version!();

/// A Datastar expression `js!` cannot write: the value of the object forms without a key
/// (`data-class`, `data-attr`, `data-style`, `data-computed`).
///
/// Implemented by the app for its own types; rendered escaped through `Display`.
#[diagnostic::on_unimplemented(
    message = "Datastar expression attributes take an `Expression`, not `{Self}`",
    label = "not a Datastar expression",
    note = "build the value with a type that implements `locksley::datastar::Expression`; string literals are not expressions"
)]
pub trait Expression: Display {}

/// A bare signal name: the value of `data-bind`, `data-indicator` and `data-ref` (the
/// forms without a key).
///
/// Implemented by the app for its signal name type; rendered escaped through `Display`.
#[diagnostic::on_unimplemented(
    message = "`data-bind`, `data-indicator` and `data-ref` take a `SignalName`, not `{Self}`",
    label = "not a Datastar signal name",
    note = "build the value with a type that implements `locksley::datastar::SignalName`"
)]
pub trait SignalName: Display {}

/// A signals object (JSON or an object expression): the value of `data-signals`
/// without a key.
///
/// Implemented by the app for its signals type; rendered escaped through `Display`.
#[diagnostic::on_unimplemented(
    message = "`data-signals` without a key takes `Signals`, not `{Self}`",
    label = "not a Datastar signals object",
    note = "build the value with a type that implements `locksley::datastar::Signals`; with a key (`data-signals:name`) the value is a `js!` value"
)]
pub trait Signals: Display {}

// A reference to a value is the value. No other impls: the app implements the traits for
// its own types.
impl<T: Expression + ?Sized> Expression for &T {}

impl<T: SignalName + ?Sized> SignalName for &T {}

impl<T: Signals + ?Sized> Signals for &T {}

// The value traits of the `js!` kinds. Each takes the `js!` values of its kinds, by value
// and by reference. `do_not_recommend` on the reference impls keeps them out of rustc's
// notes: a rejected value is named as written, and the kinds are listed plainly.

mod sealed {
    use crate::js::Js;

    // The reference impls below would conflict with an app's impls for its type and for a
    // reference to it.
    #[diagnostic::on_unimplemented(
        message = "the value traits of the `js!` kinds are sealed: `{Self}` cannot implement one",
        label = "not a `js!` value",
        note = "write the value with `js!{{ .. }}`; the object forms without a key (`data-class`, `data-attr`, `data-style`, `data-computed`) take an app type that implements `locksley::datastar::Expression`"
    )]
    pub trait Sealed {}

    impl<K> Sealed for Js<K> {}

    #[diagnostic::do_not_recommend]
    impl<T: Sealed + ?Sized> Sealed for &T {}
}

/// The value of the attributes that run code: `data-on:*`, `data-on-*`,
/// `data-init`, `data-effect`. A `js!` value of any kind.
///
/// Sealed: only `js!` values implement it.
#[diagnostic::on_unimplemented(
    message = "`data-on:*`, `data-init` and the other attributes that run code take `js!{{ .. }}`, not `{Self}`",
    label = "not a `js!` value",
    note = "write `js!{{ .. }}`, or pass a `Js` value built with `js!`"
)]
pub trait StatementValue: sealed::Sealed {
    #[doc(hidden)]
    fn write_value(&self, output: &mut Output);
}

#[diagnostic::do_not_recommend]
impl<T: StatementValue + ?Sized> StatementValue for &T {
    fn write_value(&self, output: &mut Output) {
        T::write_value(self, output);
    }
}

impl StatementValue for Js<Bool> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl StatementValue for Js<Num> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl StatementValue for Js<Str> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl StatementValue for Js<Stmts> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl StatementValue for Js<Any> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

/// The value of `data-show` and `data-class:*`: a `Bool`.
///
/// Sealed: only `js!` values implement it. `data-class` without a key takes an app type,
/// an [`Expression`].
#[diagnostic::on_unimplemented(
    message = "`data-show` and `data-class:*` take a condition (`Js<Bool>`), not `{Self}`",
    label = "not a condition",
    note = "compare to get a `Bool`: `js!{{ $pop != \"\" }}`; `js!` has no truthiness"
)]
pub trait ConditionValue: sealed::Sealed {
    #[doc(hidden)]
    fn write_value(&self, output: &mut Output);
}

#[diagnostic::do_not_recommend]
impl<T: ConditionValue + ?Sized> ConditionValue for &T {
    fn write_value(&self, output: &mut Output) {
        T::write_value(self, output);
    }
}

impl ConditionValue for Js<Bool> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl ConditionValue for Js<Any> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

/// The value of `data-text` and `data-style:*`: a `Str` or a `Num`.
///
/// Sealed: only `js!` values implement it. `data-style` without a key takes an app type,
/// an [`Expression`].
#[diagnostic::on_unimplemented(
    message = "`data-text` and `data-style:*` take text or a number (`Js<Str>`, `Js<Num>`), not `{Self}`",
    label = "not text or a number",
    note = "choose the text with `? :`: `js!{{ $open ? \"Zu\" : \"Auf\" }}`"
)]
pub trait TextValue: sealed::Sealed {
    #[doc(hidden)]
    fn write_value(&self, output: &mut Output);
}

#[diagnostic::do_not_recommend]
impl<T: TextValue + ?Sized> TextValue for &T {
    fn write_value(&self, output: &mut Output) {
        T::write_value(self, output);
    }
}

impl TextValue for Js<Str> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl TextValue for Js<Num> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl TextValue for Js<Any> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

/// The value of `data-attr:*`, `data-computed:*` and `data-signals:*`: any value
/// kind, not statements.
///
/// Sealed: only `js!` values implement it. `data-attr` and `data-computed` without a key
/// take an app type, an [`Expression`].
#[diagnostic::on_unimplemented(
    message = "`data-attr:*`, `data-computed:*` and `data-signals:*` take a value, not `{Self}`",
    label = "not a value",
    note = "statements (`if`, `;`, assignments) belong in `data-on:*`"
)]
pub trait AttrValue: sealed::Sealed {
    #[doc(hidden)]
    fn write_value(&self, output: &mut Output);
}

#[diagnostic::do_not_recommend]
impl<T: AttrValue + ?Sized> AttrValue for &T {
    fn write_value(&self, output: &mut Output) {
        T::write_value(self, output);
    }
}

impl AttrValue for Js<Bool> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl AttrValue for Js<Num> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl AttrValue for Js<Str> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl AttrValue for Js<Any> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

/// The value of `data-json-signals` and `data-on-signal-patch-filter`: a `Filter`.
///
/// Sealed: only `js!` values implement it.
#[diagnostic::on_unimplemented(
    message = "`data-json-signals` and `data-on-signal-patch-filter` take a filter (`Js<Filter>`), not `{Self}`",
    label = "not a filter",
    note = "write the filter with `js!`: `js!{{ include = [$name] }}`"
)]
pub trait FilterValue: sealed::Sealed {
    #[doc(hidden)]
    fn write_value(&self, output: &mut Output);
}

#[diagnostic::do_not_recommend]
impl<T: FilterValue + ?Sized> FilterValue for &T {
    fn write_value(&self, output: &mut Output) {
        T::write_value(self, output);
    }
}

// Not for `Js<Any>`: a JS function can return `null`, on which Datastar throws.
impl FilterValue for Js<Filter> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

/// The value of `data-attr:` with a boolean ARIA state (`aria-expanded`, `aria-pressed`,
/// ...): a `Bool` renders as `String(..)`.
///
/// Datastar removes an attribute for `false` and leaves it empty for `true`, while ARIA
/// needs the text `true` or `false`. Other kinds render as they are.
///
/// Sealed: only `js!` values implement it.
#[diagnostic::on_unimplemented(
    message = "`data-attr:aria-*` takes a value, not `{Self}`",
    label = "not a value",
    note = "statements (`if`, `;`, assignments) belong in `data-on:*`"
)]
pub trait AriaValue: sealed::Sealed {
    #[doc(hidden)]
    fn write_value(&self, output: &mut Output);
}

#[diagnostic::do_not_recommend]
impl<T: AriaValue + ?Sized> AriaValue for &T {
    fn write_value(&self, output: &mut Output) {
        T::write_value(self, output);
    }
}

impl AriaValue for Js<Bool> {
    fn write_value(&self, output: &mut Output) {
        output.push_text("String(");
        output.push_text(self.text());
        output.push_text(")");
    }
}

impl AriaValue for Js<Num> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl AriaValue for Js<Str> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl AriaValue for Js<Any> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}
