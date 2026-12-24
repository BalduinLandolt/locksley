//! Datastar values (feature `datastar`, Datastar 1.0.5): the traits a `data-*`
//! attribute's value goes through.
//!
//! Which attribute takes which trait:
//! <https://balduinlandolt.github.io/locksley/reference/datastar.html#values>.

use core::fmt::Display;

use crate::{
    Output,
    js::{Any, Bool, Js, Num, Stmts, Str},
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
/// (`data-class`, `data-attr`, `data-style`, `data-computed`), `data-json-signals` and
/// `data-on-signal-patch-filter`.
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
// and by reference. The impls are written out, so rustc's notes on a rejected value list
// them plainly.

/// The value of the attributes that run code: `data-on:*`, `data-on-*`,
/// `data-init`, `data-effect`. A `js!` value of any kind.
#[diagnostic::on_unimplemented(
    message = "`data-on:*`, `data-init` and the other attributes that run code take `js!{{ .. }}`, not `{Self}`",
    label = "not a `js!` value",
    note = "write `js!{{ .. }}`, or pass a `Js` value built with `js!`"
)]
pub trait StatementValue {
    #[doc(hidden)]
    fn write_value(&self, output: &mut Output);
}

impl StatementValue for Js<Bool> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl StatementValue for &Js<Bool> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl StatementValue for Js<Num> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl StatementValue for &Js<Num> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl StatementValue for Js<Str> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl StatementValue for &Js<Str> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl StatementValue for Js<Stmts> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl StatementValue for &Js<Stmts> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl StatementValue for Js<Any> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl StatementValue for &Js<Any> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

/// The value of `data-show` and `data-class:*`: a `Bool`.
#[diagnostic::on_unimplemented(
    message = "`data-show` and `data-class:*` take a condition (`Js<Bool>`), not `{Self}`",
    label = "not a condition",
    note = "compare to get a `Bool`: `js!{{ $pop != \"\" }}`; `js!` has no truthiness"
)]
pub trait ConditionValue {
    #[doc(hidden)]
    fn write_value(&self, output: &mut Output);
}

impl ConditionValue for Js<Bool> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl ConditionValue for &Js<Bool> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl ConditionValue for Js<Any> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl ConditionValue for &Js<Any> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

/// The value of `data-text` and `data-style:*`: a `Str` or a `Num`.
#[diagnostic::on_unimplemented(
    message = "`data-text` and `data-style:*` take text or a number (`Js<Str>`, `Js<Num>`), not `{Self}`",
    label = "not text or a number",
    note = "choose the text with `? :`: `js!{{ $open ? \"Zu\" : \"Auf\" }}`"
)]
pub trait TextValue {
    #[doc(hidden)]
    fn write_value(&self, output: &mut Output);
}

impl TextValue for Js<Str> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl TextValue for &Js<Str> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl TextValue for Js<Num> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl TextValue for &Js<Num> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl TextValue for Js<Any> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl TextValue for &Js<Any> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

/// The value of `data-attr:*`, `data-computed:*` and `data-signals:*`: any value
/// kind, not statements.
#[diagnostic::on_unimplemented(
    message = "`data-attr:*`, `data-computed:*` and `data-signals:*` take a value, not `{Self}`",
    label = "not a value",
    note = "statements (`if`, `;`, assignments) belong in `data-on:*`"
)]
pub trait AttrValue {
    #[doc(hidden)]
    fn write_value(&self, output: &mut Output);
}

impl AttrValue for Js<Bool> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl AttrValue for &Js<Bool> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl AttrValue for Js<Num> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl AttrValue for &Js<Num> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl AttrValue for Js<Str> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl AttrValue for &Js<Str> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl AttrValue for Js<Any> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl AttrValue for &Js<Any> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

/// The value of `data-attr:` with a boolean ARIA state (`aria-expanded`, `aria-pressed`,
/// ...): a `Bool` renders as `String(..)`.
///
/// Datastar removes an attribute for `false` and leaves it empty for `true`, while ARIA
/// needs the text `true` or `false`. Other kinds render as they are.
#[diagnostic::on_unimplemented(
    message = "`data-attr:aria-*` takes a value, not `{Self}`",
    label = "not a value",
    note = "statements (`if`, `;`, assignments) belong in `data-on:*`"
)]
pub trait AriaValue {
    #[doc(hidden)]
    fn write_value(&self, output: &mut Output);
}

impl AriaValue for Js<Bool> {
    fn write_value(&self, output: &mut Output) {
        output.push_text("String(");
        output.push_text(self.text());
        output.push_text(")");
    }
}

impl AriaValue for &Js<Bool> {
    fn write_value(&self, output: &mut Output) {
        AriaValue::write_value(&**self, output);
    }
}

impl AriaValue for Js<Num> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl AriaValue for &Js<Num> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl AriaValue for Js<Str> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl AriaValue for &Js<Str> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl AriaValue for Js<Any> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}

impl AriaValue for &Js<Any> {
    fn write_value(&self, output: &mut Output) {
        output.push_text(self.text());
    }
}
