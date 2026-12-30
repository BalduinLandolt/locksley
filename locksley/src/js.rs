//! `js!` values (feature `datastar`): typed Datastar expressions.
//!
//! [`js!`](crate::js!) expands to calls of the functions in this module, and every value
//! has a kind ([`Bool`], [`Num`], [`Str`], [`Stmts`], [`Any`], [`Data`],
//! [`Filter`]) that rustc checks. A [`Js`] is never made from a runtime string. The grammar
//! and the kind rules:
//! <https://balduinlandolt.github.io/locksley/reference/js.html>.

use alloc::{
    borrow::{Cow, ToOwned},
    format,
    string::{String, ToString},
    vec::Vec,
};
use core::{fmt, marker::PhantomData};

use crate::Id;

/// The kind of a `Bool` value.
#[derive(Debug, Clone, Copy)]
pub struct Bool;

/// The kind of a number.
#[derive(Debug, Clone, Copy)]
pub struct Num;

/// The kind of a string.
#[derive(Debug, Clone, Copy)]
pub struct Str;

/// The kind of statements: assignments, `if`, `;`, actions.
#[derive(Debug, Clone, Copy)]
pub struct Stmts;

/// The kind of an untyped value: `null`, the result of a JS function without a declared
/// type. It matches every value kind.
#[derive(Debug, Clone, Copy)]
pub struct Any;

/// The kind of an object `{ name: value }` and of [`json(..)`](crate::json()): what only the
/// `payload` of a backend action takes.
#[derive(Debug, Clone, Copy)]
pub struct Data;

/// The kind of a filter, `js!{ include = [$q] }`: the value of `data-json-signals` and
/// `data-on-signal-patch-filter`.
#[derive(Debug, Clone, Copy)]
pub struct Filter;

/// Sealing: the traits whose methods hand text to a `Js` (a signal's name, a field's
/// JSON) are implemented only here, so no other crate can feed raw text into one.
mod sealed {
    pub trait Sealed {}
    impl Sealed for super::Bool {}
    impl Sealed for super::Num {}
    impl Sealed for super::Str {}
    impl Sealed for super::Stmts {}
    impl Sealed for super::Any {}
    impl Sealed for super::Data {}
    impl Sealed for super::Filter {}

    pub trait SealedSignal {}
    impl<K> SealedSignal for super::Signal<K> {}
    impl<T: SealedSignal + ?Sized> SealedSignal for &T {}

    pub trait SealedSignalType {}
    impl SealedSignalType for bool {}
    impl SealedSignalType for i8 {}
    impl SealedSignalType for i16 {}
    impl SealedSignalType for i32 {}
    impl SealedSignalType for i64 {}
    impl SealedSignalType for u8 {}
    impl SealedSignalType for u16 {}
    impl SealedSignalType for u32 {}
    impl SealedSignalType for f64 {}
    impl SealedSignalType for alloc::string::String {}
    impl SealedSignalType for &str {}
    impl SealedSignalType for alloc::borrow::Cow<'_, str> {}
}

/// A kind: [`Bool`], [`Num`], [`Str`], [`Stmts`], [`Any`], [`Data`] or [`Filter`].
pub trait Kind: sealed::Sealed + 'static {}

impl Kind for Bool {}
impl Kind for Num {}
impl Kind for Str {}
impl Kind for Stmts {}
impl Kind for Any {}
impl Kind for Data {}
impl Kind for Filter {}

/// JavaScript precedence, from loosest to tightest (only the levels `js!` writes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Prec {
    /// An `if` statement (an `else` branch that is one prints as `else if`).
    If,
    /// Statements: `a; b`.
    Statement,
    /// `a = b`, `a ? b : c`.
    Assign,
    Or,
    And,
    Equality,
    Relational,
    /// `!a`, a negative number.
    Unary,
    /// `a.b`, `a()`.
    Postfix,
    /// Literals, signals.
    Primary,
}

/// A `js!` value of kind `K`: the JavaScript text and its precedence.
///
/// Built only by [`js!`](crate::js!) (and the functions it expands to) from its fixed
/// tokens, JSON-encoded Rust values, typed signals, routes and other `Js` values.
/// `Display` gives the text; `Debug` is redacted, because a value may embed user text.
pub struct Js<K> {
    text: String,
    prec: Prec,
    kind: PhantomData<fn() -> K>,
}

impl<K> Clone for Js<K> {
    fn clone(&self) -> Self {
        Self::new(self.text.clone(), self.prec)
    }
}

impl<K> fmt::Debug for Js<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Js(..)")
    }
}

impl<K> fmt::Display for Js<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

impl<K> Js<K> {
    fn new(text: String, prec: Prec) -> Self {
        Self {
            text,
            prec,
            kind: PhantomData,
        }
    }

    /// The text, parenthesised if the value binds looser than `min`.
    fn operand(&self, min: Prec) -> Cow<'_, str> {
        if self.prec < min {
            Cow::Owned(format!("({})", self.text))
        } else {
            Cow::Borrowed(&self.text)
        }
    }

    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    fn retype<T>(self) -> Js<T> {
        Js::new(self.text, self.prec)
    }
}

/// The JSON text of a string, with `;` written as `\u003b` (Datastar splits value
/// expressions at `;`, and its string matching there trips over a string ending in a
/// backslash).
fn json_string(value: &str) -> String {
    serde_json::to_string(value)
        .unwrap_or_default()
        .replace(';', "\\u003b")
}

/// A Rust value that `js!` takes as data: it renders as a JSON literal of its kind.
#[diagnostic::on_unimplemented(
    message = "js!: `{Self}` cannot be a value in `js!`",
    label = "not a `js!` value",
    note = "Rust values in `js!` are `bool`, integers up to 32 bits, `i64`, `f64`, `str`, `String`, `Cow<str>`, `Id` and `Js` values; `u64`, `usize` and 128-bit integers do not fit a JavaScript number",
    note = "a backend action's `payload` also takes any `Serialize` value as `locksley::json(&value)`"
)]
pub trait ToJs {
    /// The kind of the value.
    type Kind: Kind;

    /// The value as a JSON literal (or the `Js` value itself).
    fn to_js(&self) -> Js<Self::Kind>;
}

impl ToJs for bool {
    type Kind = Bool;

    fn to_js(&self) -> Js<Bool> {
        Js::new(
            if *self { "true" } else { "false" }.to_owned(),
            Prec::Primary,
        )
    }
}

macro_rules! integer_to_js {
    ($($ty:ty),*) => {$(
        impl ToJs for $ty {
            type Kind = Num;

            fn to_js(&self) -> Js<Num> {
                let prec = if *self < 0 as $ty { Prec::Unary } else { Prec::Primary };
                Js::new(itoa::Buffer::new().format(*self).to_owned(), prec)
            }
        }
    )*};
}

integer_to_js!(i8, i16, i32, i64, u8, u16, u32);

impl ToJs for f64 {
    type Kind = Num;

    /// JSON's number text, and `NaN`, `Infinity` or `-Infinity`, which JSON has no text for.
    fn to_js(&self) -> Js<Num> {
        let prec = if self.is_sign_negative() && *self != 0.0 {
            Prec::Unary
        } else {
            Prec::Primary
        };
        let text = if self.is_nan() {
            "NaN".to_owned()
        } else if self.is_infinite() {
            if *self > 0.0 { "Infinity" } else { "-Infinity" }.to_owned()
        } else {
            serde_json::to_string(self).unwrap_or_default()
        };
        Js::new(text, prec)
    }
}

impl ToJs for str {
    type Kind = Str;

    fn to_js(&self) -> Js<Str> {
        Js::new(json_string(self), Prec::Primary)
    }
}

impl ToJs for String {
    type Kind = Str;

    fn to_js(&self) -> Js<Str> {
        self.as_str().to_js()
    }
}

impl ToJs for Cow<'_, str> {
    type Kind = Str;

    fn to_js(&self) -> Js<Str> {
        self.as_ref().to_js()
    }
}

impl ToJs for Id<'_> {
    type Kind = Str;

    /// The written id (a family member included) as a JSON string.
    fn to_js(&self) -> Js<Str> {
        match self.name() {
            Some(name) => name.to_js(),
            None => self.to_string().to_js(),
        }
    }
}

impl ToJs for crate::Json {
    type Kind = Data;

    fn to_js(&self) -> Js<Data> {
        // JSON has a `;` only inside strings.
        Js::new(self.text().replace(';', "\\u003b"), Prec::Primary)
    }
}

impl<K: Kind> ToJs for Js<K> {
    type Kind = K;

    fn to_js(&self) -> Js<K> {
        self.clone()
    }
}

impl<T: ToJs + ?Sized> ToJs for &T {
    type Kind = T::Kind;

    fn to_js(&self) -> Js<T::Kind> {
        (**self).to_js()
    }
}

/// A Rust value in value position: `js!{ $id == person.id.0 }`.
#[doc(hidden)]
pub fn rust<T: ToJs + ?Sized>(value: &T) -> Js<T::Kind> {
    value.to_js()
}

/// A Rust value in statement position: only statements (`Js<Stmts>`, or `Js<Any>` from
/// a JS function) are accepted, so text never becomes code.
#[diagnostic::on_unimplemented(
    message = "js!: a `{Self}` is a value, not a statement",
    label = "renders as a JSON value, never as code",
    note = "Rust values in `js!` are data; to set a signal write `$name = value`; a statement built in Rust is a `Js<Stmts>` from `js!`"
)]
pub trait IntoStmts {
    #[doc(hidden)]
    fn to_stmts(&self) -> Js<Stmts>;
}

impl IntoStmts for Js<Stmts> {
    fn to_stmts(&self) -> Js<Stmts> {
        self.clone()
    }
}

impl IntoStmts for Js<Any> {
    fn to_stmts(&self) -> Js<Stmts> {
        self.clone().retype()
    }
}

impl<T: IntoStmts + ?Sized> IntoStmts for &T {
    fn to_stmts(&self) -> Js<Stmts> {
        (**self).to_stmts()
    }
}

#[doc(hidden)]
pub fn stmt<T: IntoStmts + ?Sized>(value: &T) -> Js<Stmts> {
    value.to_stmts()
}

/// A JavaScript expression used as a statement (any kind).
#[doc(hidden)]
pub fn expr_stmt<K: Kind>(value: Js<K>) -> Js<Stmts> {
    value.retype()
}

// Every constructor takes a typed value, never text: literals go through the JSON of
// `ToJs`, a member is a function and an action an enum variant whose text is written here.

/// A string literal: its JSON.
#[doc(hidden)]
pub fn lit_str(value: &str) -> Js<Str> {
    value.to_js()
}

/// An integer literal (the macro accepts only magnitudes up to 2^53).
#[doc(hidden)]
pub fn lit_int(value: i64) -> Js<Num> {
    value.to_js()
}

/// A number literal with a fraction or an exponent: its JSON.
#[doc(hidden)]
pub fn lit_float(value: f64) -> Js<Num> {
    value.to_js()
}

/// `true` or `false`.
#[doc(hidden)]
pub fn lit_bool(value: bool) -> Js<Bool> {
    value.to_js()
}

/// `null` (kind `Any`).
#[doc(hidden)]
pub fn null() -> Js<Any> {
    Js::new("null".to_owned(), Prec::Primary)
}

// The members: one function per row of the member tables in `locksley_syntax::js`, in the
// module of its receiver and under its JavaScript name. `js!` calls it by that path, and
// the return type is the member's kind.

fn member<K>(text: &'static str) -> Js<K> {
    Js::new(text.to_owned(), Prec::Postfix)
}

/// The members of `evt`.
#[doc(hidden)]
#[allow(non_snake_case, reason = "the JavaScript members' names")]
pub mod evt {
    use super::{Bool, Js, Num, Stmts, Str, member};

    pub fn key() -> Js<Str> {
        member("evt.key")
    }

    pub fn pointerType() -> Js<Str> {
        member("evt.pointerType")
    }

    pub fn clientX() -> Js<Num> {
        member("evt.clientX")
    }

    pub fn clientY() -> Js<Num> {
        member("evt.clientY")
    }

    pub fn ctrlKey() -> Js<Bool> {
        member("evt.ctrlKey")
    }

    pub fn metaKey() -> Js<Bool> {
        member("evt.metaKey")
    }

    pub fn shiftKey() -> Js<Bool> {
        member("evt.shiftKey")
    }

    pub fn altKey() -> Js<Bool> {
        member("evt.altKey")
    }

    pub fn repeat() -> Js<Bool> {
        member("evt.repeat")
    }

    pub fn isComposing() -> Js<Bool> {
        member("evt.isComposing")
    }

    pub fn preventDefault() -> Js<Stmts> {
        member("evt.preventDefault()")
    }

    pub fn stopPropagation() -> Js<Stmts> {
        member("evt.stopPropagation()")
    }
}

/// The members of `el`.
#[doc(hidden)]
pub mod el {
    use super::{Js, Stmts, member};

    pub fn focus() -> Js<Stmts> {
        member("el.focus()")
    }

    pub fn blur() -> Js<Stmts> {
        member("el.blur()")
    }

    pub fn remove() -> Js<Stmts> {
        member("el.remove()")
    }
}

/// The members of a `Str` value, which is the first argument.
#[doc(hidden)]
#[allow(non_snake_case, reason = "the JavaScript members' names")]
pub mod string {
    use super::{Bool, Js, Num, Prec, Str, StrLike, format};

    pub fn trim<K: StrLike>(receiver: Js<K>) -> Js<Str> {
        Js::new(
            format!("{}.trim()", receiver.operand(Prec::Postfix)),
            Prec::Postfix,
        )
    }

    pub fn startsWith<K: StrLike, V: StrLike>(receiver: Js<K>, value: Js<V>) -> Js<Bool> {
        method(&receiver, "startsWith", &value)
    }

    pub fn endsWith<K: StrLike, V: StrLike>(receiver: Js<K>, value: Js<V>) -> Js<Bool> {
        method(&receiver, "endsWith", &value)
    }

    pub fn includes<K: StrLike, V: StrLike>(receiver: Js<K>, value: Js<V>) -> Js<Bool> {
        method(&receiver, "includes", &value)
    }

    pub fn length<K: StrLike>(receiver: Js<K>) -> Js<Num> {
        Js::new(
            format!("{}.length", receiver.operand(Prec::Postfix)),
            Prec::Postfix,
        )
    }

    fn method<K, V>(receiver: &Js<K>, name: &str, value: &Js<V>) -> Js<Bool> {
        Js::new(
            format!(
                "{}.{name}({})",
                receiver.operand(Prec::Postfix),
                value.operand(Prec::Assign)
            ),
            Prec::Postfix,
        )
    }
}

/// What a `js!` (or a part of one) with errors expands to, so the errors are the only
/// ones reported: no text, any kind (`Any` in value positions, `Stmts` in statement
/// positions, inferred for a whole standalone `js!`).
#[doc(hidden)]
pub fn error<K: Kind>() -> Js<K> {
    Js::new(String::new(), Prec::Primary)
}

/// A typed signal: the name of a field of a [`derive(Signals)`](crate::Signals) struct and
/// the kind of its type. `$name` in `js!` refers to the constant `signal::name`.
pub struct Signal<K> {
    name: &'static str,
    kind: PhantomData<fn() -> K>,
}

impl<K> Signal<K> {
    /// A signal called `name`.
    ///
    /// # Panics
    ///
    /// Unless `name` is a Datastar signal name: ASCII letters, digits and `_`, not
    /// starting with a digit, without `__`. In a `const` that is a compile error.
    pub const fn new(name: &'static str) -> Self {
        let bytes = name.as_bytes();
        assert!(!bytes.is_empty(), "signal names must not be empty");
        assert!(
            !bytes[0].is_ascii_digit(),
            "signal names must not start with a digit"
        );
        let mut i = 0;
        while i < bytes.len() {
            assert!(
                bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_',
                "signal names are ASCII letters, digits and `_`"
            );
            assert!(
                !(bytes[i] == b'_' && i + 1 < bytes.len() && bytes[i + 1] == b'_'),
                "signal names cannot contain `__`"
            );
            i += 1;
        }
        Self {
            name,
            kind: PhantomData,
        }
    }

    /// The signal's name.
    pub const fn name(&self) -> &'static str {
        self.name
    }
}

impl<K> Clone for Signal<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for Signal<K> {}

impl<K> fmt::Debug for Signal<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Signal").field(&self.name).finish()
    }
}

/// The bare name, for `data-bind=(signal)`.
impl<K> fmt::Display for Signal<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name)
    }
}

impl<K> crate::datastar::SignalName for Signal<K> {}

/// A signal value for `$(expr)`: a [`Signal`] or a reference to one. Sealed: the name
/// it gives is printed after `$`, so only a [`Signal`] (whose name `Signal::new`
/// checks) implements it.
#[diagnostic::on_unimplemented(
    message = "js!: `$(..)` takes a `Signal`, not `{Self}`",
    label = "not a `Signal`",
    note = "signals come from `derive(Signals)`; `$name` refers to `signal::name`"
)]
pub trait AsSignal: sealed::SealedSignal {
    /// The kind of the signal's value.
    type Kind: Kind;

    #[doc(hidden)]
    fn signal_name(&self) -> &'static str;
}

impl<K: Kind> AsSignal for Signal<K> {
    type Kind = K;

    fn signal_name(&self) -> &'static str {
        self.name
    }
}

impl<T: AsSignal + ?Sized> AsSignal for &T {
    type Kind = T::Kind;

    fn signal_name(&self) -> &'static str {
        (**self).signal_name()
    }
}

/// `$name`.
#[doc(hidden)]
pub fn signal<S: AsSignal + ?Sized>(signal: &S) -> Js<S::Kind> {
    Js::new(format!("${}", signal.signal_name()), Prec::Primary)
}

/// `$name = value`.
#[doc(hidden)]
pub fn assign<S: AsSignal + ?Sized, V: Assignable<S::Kind>>(signal: &S, value: Js<V>) -> Js<Stmts> {
    Js::new(
        format!(
            "${} = {}",
            signal.signal_name(),
            value.operand(Prec::Assign)
        ),
        Prec::Assign,
    )
}

/// `Self` (the right side) can be compared with `L` (the left side) by `==` and `!=`:
/// the same kind, or `Any`.
#[diagnostic::on_unimplemented(
    message = "js!: cannot compare `{L}` with `{Self}`",
    label = "a `{Self}` value",
    note = "both sides of `==` and `!=` need the same kind: compare a number with a number (`3`) or a Rust value (`person.id.0`)"
)]
pub trait Comparable<L> {}

/// A value of kind `Self` can be assigned to a signal of kind `S`.
#[diagnostic::on_unimplemented(
    message = "js!: cannot assign a `{Self}` value to a `{S}` signal",
    label = "a `{Self}` value",
    note = "a signal takes values of its field's kind (`derive(Signals)`)"
)]
pub trait Assignable<S> {}

/// A value of kind `Self` can be passed where a `P` is declared (an app function's
/// parameter).
#[diagnostic::on_unimplemented(
    message = "js!: this argument is a `{Self}`, the function takes a `{P}`",
    label = "a `{Self}` value"
)]
pub trait ArgKind<P> {}

/// The branches of `? :`: `Self` (the second branch) has the kind of `A` (the first), or
/// one of them is `Any`. The `? :` has the first branch's kind.
#[diagnostic::on_unimplemented(
    message = "js!: the branches of `? :` have different kinds, `{A}` and `{Self}`",
    label = "a `{Self}` value",
    note = "both branches of `cond ? a : b` need the same kind; statements choose with `if`/`else`; in a `payload`, `json(..)` stands before `null`"
)]
pub trait Branch<A> {}

// The pairs of kinds that agree: the same kind, or `Any` on either side. Written out
// (not generated by a macro), so rustc's notes on a kind error list them plainly.
impl Comparable<Bool> for Bool {}
impl Comparable<Num> for Num {}
impl Comparable<Str> for Str {}
impl Comparable<Any> for Any {}
impl Comparable<Any> for Bool {}
impl Comparable<Any> for Num {}
impl Comparable<Any> for Str {}
impl Comparable<Bool> for Any {}
impl Comparable<Num> for Any {}
impl Comparable<Str> for Any {}

impl Assignable<Bool> for Bool {}
impl Assignable<Num> for Num {}
impl Assignable<Str> for Str {}
impl Assignable<Any> for Any {}
impl Assignable<Any> for Bool {}
impl Assignable<Any> for Num {}
impl Assignable<Any> for Str {}
impl Assignable<Bool> for Any {}
impl Assignable<Num> for Any {}
impl Assignable<Str> for Any {}

impl ArgKind<Bool> for Bool {}
impl ArgKind<Num> for Num {}
impl ArgKind<Str> for Str {}
impl ArgKind<Any> for Any {}
impl ArgKind<Any> for Bool {}
impl ArgKind<Any> for Num {}
impl ArgKind<Any> for Str {}
impl ArgKind<Bool> for Any {}
impl ArgKind<Num> for Any {}
impl ArgKind<Str> for Any {}

impl Branch<Bool> for Bool {}
impl Branch<Num> for Num {}
impl Branch<Str> for Str {}
impl Branch<Any> for Any {}
impl Branch<Any> for Bool {}
impl Branch<Any> for Num {}
impl Branch<Any> for Str {}
impl Branch<Bool> for Any {}
impl Branch<Num> for Any {}
impl Branch<Str> for Any {}
impl Branch<Data> for Data {}
impl Branch<Data> for Any {}
// Two branches of statements or filters: the first branch reports that they are not a value,
// and these impls keep the second from repeating it as a kind mismatch.
impl Branch<Stmts> for Stmts {}
impl Branch<Filter> for Filter {}

/// `Bool` (or `Any`): the operand of `&&`, `||` and `!`.
#[diagnostic::on_unimplemented(
    message = "js!: `&&`, `||` and `!` take `Bool` values, not `{Self}`",
    label = "a `{Self}` value",
    note = "`js!` has no truthiness: compare instead, as in `$pop != \"\"` or `$count > 0`"
)]
pub trait Logical {}

/// `Bool` (or `Any`): the condition of `if` and `? :`.
#[diagnostic::on_unimplemented(
    message = "js!: a condition is a `Bool`, not `{Self}`",
    label = "a `{Self}` value",
    note = "`js!` has no truthiness: compare instead, as in `if $pop != \"\" {{ .. }}`"
)]
pub trait Condition {}

/// `Num` (or `Any`): the operands of `<`, `>`, `<=` and `>=`.
#[diagnostic::on_unimplemented(
    message = "js!: `<`, `>`, `<=` and `>=` compare numbers, not `{Self}`",
    label = "a `{Self}` value",
    note = "compare strings with `==` and `!=`"
)]
pub trait Ordered {}

/// `Str` (or `Any`): the receiver of the string members.
#[diagnostic::on_unimplemented(
    message = "js!: `.trim()`, `.startsWith()`, `.endsWith()`, `.includes()` and `.length` are for `Str` values, not `{Self}`",
    label = "a `{Self}` value"
)]
pub trait StrLike {}

/// A value kind (not [`Stmts`]).
#[diagnostic::on_unimplemented(
    message = "js!: a `{Self}` is not a value",
    label = "a `{Self}` here",
    note = "a value is a `Bool`, a `Num`, a `Str` or `Any`; statements choose with `if`/`else`, not `? :`; choose a filter in Rust"
)]
pub trait ValueKind: Kind {}

impl Logical for Bool {}
impl Logical for Any {}
impl Condition for Bool {}
impl Condition for Any {}
impl Ordered for Num {}
impl Ordered for Any {}
impl StrLike for Str {}
impl StrLike for Any {}
impl ValueKind for Bool {}
impl ValueKind for Num {}
impl ValueKind for Str {}
impl ValueKind for Any {}
// For `? :`: nothing compares with it.
impl ValueKind for Data {}

fn binary<A, B, K>(a: &Js<A>, op: &str, b: &Js<B>, prec: Prec, left: Prec, right: Prec) -> Js<K> {
    Js::new(
        format!("{} {op} {}", a.operand(left), b.operand(right)),
        prec,
    )
}

/// `a === b`.
#[doc(hidden)]
pub fn eq<A: ValueKind, B: Comparable<A>>(a: Js<A>, b: Js<B>) -> Js<Bool> {
    binary(
        &a,
        "===",
        &b,
        Prec::Equality,
        Prec::Relational,
        Prec::Relational,
    )
}

/// `a !== b`.
#[doc(hidden)]
pub fn ne<A: ValueKind, B: Comparable<A>>(a: Js<A>, b: Js<B>) -> Js<Bool> {
    binary(
        &a,
        "!==",
        &b,
        Prec::Equality,
        Prec::Relational,
        Prec::Relational,
    )
}

/// `a < b`.
#[doc(hidden)]
pub fn lt<A: Ordered, B: Ordered>(a: Js<A>, b: Js<B>) -> Js<Bool> {
    binary(&a, "<", &b, Prec::Relational, Prec::Unary, Prec::Unary)
}

/// `a > b`.
#[doc(hidden)]
pub fn gt<A: Ordered, B: Ordered>(a: Js<A>, b: Js<B>) -> Js<Bool> {
    binary(&a, ">", &b, Prec::Relational, Prec::Unary, Prec::Unary)
}

/// `a <= b`.
#[doc(hidden)]
pub fn le<A: Ordered, B: Ordered>(a: Js<A>, b: Js<B>) -> Js<Bool> {
    binary(&a, "<=", &b, Prec::Relational, Prec::Unary, Prec::Unary)
}

/// `a >= b`.
#[doc(hidden)]
pub fn ge<A: Ordered, B: Ordered>(a: Js<A>, b: Js<B>) -> Js<Bool> {
    binary(&a, ">=", &b, Prec::Relational, Prec::Unary, Prec::Unary)
}

/// `a && b`.
#[doc(hidden)]
pub fn and<A: Logical, B: Logical>(a: Js<A>, b: Js<B>) -> Js<Bool> {
    binary(&a, "&&", &b, Prec::And, Prec::And, Prec::Equality)
}

/// `a || b`.
#[doc(hidden)]
pub fn or<A: Logical, B: Logical>(a: Js<A>, b: Js<B>) -> Js<Bool> {
    binary(&a, "||", &b, Prec::Or, Prec::Or, Prec::And)
}

/// `!a`.
#[doc(hidden)]
pub fn not<A: Logical>(a: Js<A>) -> Js<Bool> {
    Js::new(format!("!{}", a.operand(Prec::Unary)), Prec::Unary)
}

/// `cond ? a : b`.
#[doc(hidden)]
pub fn cond<C: Condition, A: ValueKind, B: Branch<A>>(c: Js<C>, a: Js<A>, b: Js<B>) -> Js<A> {
    Js::new(
        format!(
            "{} ? {} : {}",
            c.operand(Prec::Or),
            a.operand(Prec::Assign),
            b.operand(Prec::Assign)
        ),
        Prec::Assign,
    )
}

/// `if (cond) { then }`.
#[doc(hidden)]
pub fn if_<C: Condition>(c: Js<C>, then: Js<Stmts>) -> Js<Stmts> {
    Js::new(format!("if ({}) {{ {} }}", c.text, then.text), Prec::If)
}

/// `if (cond) { then } else { otherwise }`, or `else if` when `otherwise` is a single
/// `if` statement.
#[doc(hidden)]
pub fn if_else<C: Condition>(c: Js<C>, then: Js<Stmts>, otherwise: Js<Stmts>) -> Js<Stmts> {
    let otherwise = if otherwise.prec == Prec::If {
        otherwise.text
    } else {
        format!("{{ {} }}", otherwise.text)
    };
    Js::new(
        format!("if ({}) {{ {} }} else {otherwise}", c.text, then.text),
        Prec::If,
    )
}

/// `a; b; c`.
#[doc(hidden)]
pub fn seq<const N: usize>(stmts: [Js<Stmts>; N]) -> Js<Stmts> {
    let texts: Vec<&str> = stmts.iter().map(|stmt| stmt.text.as_str()).collect();
    Js::new(texts.join("; "), Prec::Statement)
}

/// The value of `#(expr)` in `js!`: an [`Id`] (a fixed id or a family member) or a string;
/// with the feature `strict-values` only an `Id`.
///
/// This is the bound of the `#(expr)` form: `js!` calls [`id`] with the value, so what is
/// accepted is decided by the impls here.
#[cfg_attr(
    not(feature = "strict-values"),
    diagnostic::on_unimplemented(
        message = "js!: `#(..)` takes an `Id` or a string, not `{Self}`",
        label = "not an id"
    )
)]
#[cfg_attr(
    feature = "strict-values",
    diagnostic::on_unimplemented(
        message = "with the feature `strict-values`, `js!`'s `#(..)` takes an `Id`, not `{Self}`",
        label = "not an `Id`",
        note = "write a family (`#task-(x)`, declared in `locksley::ids!`) or a declared id (`#name`), or use `Id::new(&s)` for an id from data; e.g. `@focusId(#row-link-(task))`"
    )
)]
pub trait JsId {
    /// The id as a JSON string.
    #[doc(hidden)]
    fn id_js(&self) -> Js<Str>;
}

impl JsId for Id<'_> {
    fn id_js(&self) -> Js<Str> {
        self.to_js()
    }
}

#[cfg(not(feature = "strict-values"))]
impl JsId for str {
    fn id_js(&self) -> Js<Str> {
        self.to_js()
    }
}

#[cfg(not(feature = "strict-values"))]
impl JsId for String {
    fn id_js(&self) -> Js<Str> {
        self.to_js()
    }
}

impl<T: JsId + ?Sized> JsId for &T {
    fn id_js(&self) -> Js<Str> {
        (**self).id_js()
    }
}

/// `#(expr)`: the id as a JSON string.
#[doc(hidden)]
pub fn id<T: JsId + ?Sized>(value: &T) -> Js<Str> {
    value.id_js()
}

/// A typed route for Datastar's backend actions (`@get(route)`, `@post(route)`, ...):
/// `Display` gives the path. With the feature `axum`, every
/// `axum_extra::routing::TypedPath` is a `Route`.
#[diagnostic::on_unimplemented(
    message = "js!: `@get`, `@post`, `@put`, `@patch`, `@query` and `@delete` take a `Route`, not `{Self}`",
    label = "not a `Route`",
    note = "implement `locksley::js::Route` for the route type (`Display` gives the path), or enable the feature `axum` for axum-extra's `TypedPath`",
    note = "`&R` and `&&R` of a route `R` are taken too; dereference any other pointer to one: `@post(*r)`"
)]
pub trait Route: fmt::Display {}

#[cfg(feature = "axum")]
#[diagnostic::do_not_recommend]
impl<T: axum_extra::routing::TypedPath> Route for T {}

/// What a backend action sends.
#[doc(hidden)]
#[derive(Debug, Clone)]
pub enum Send {
    /// Every signal but the local ones, `$_name` (Datastar's default).
    All,
    /// Nothing: `{filterSignals: {include: /^$/}}`.
    None,
    /// The signals with these names, from [`Send::signals`]:
    /// `{filterSignals: {include: /^(a|b)(\.|$)/}}`.
    Signals(Vec<SignalName>),
    /// The form with the id, or the form around the element: `{contentType: "form"}`.
    Form(Option<FormId>),
    /// A value in place of the signals: `{payload: ..}`.
    Payload(Js<Data>),
}

impl Send {
    /// `signals = [$a, $b]`.
    pub fn signals<const N: usize>(names: [SignalName; N]) -> Self {
        Self::Signals(names.to_vec())
    }
}

/// The name of a signal, from [`signal_name`].
#[doc(hidden)]
#[derive(Debug, Clone, Copy)]
pub struct SignalName(&'static str);

/// A signal in `signals = [..]`.
#[doc(hidden)]
pub fn signal_name<S: AsSignal + ?Sized>(signal: &S) -> SignalName {
    SignalName(signal.signal_name())
}

/// The regular expression that matches these signals and the values inside them. Datastar
/// tests the path of each value: `a`, or `a.b` inside an object.
fn signals_pattern(names: &[SignalName]) -> String {
    // A signal's name has no character that is special in a regular expression.
    let names: Vec<&str> = names.iter().map(|name| name.0).collect();
    format!(r"^({})(\.|$)", names.join("|"))
}

/// A part of a filter: a regular expression.
#[doc(hidden)]
pub struct FilterPattern(String);

/// `include = [$a, $b]`.
#[doc(hidden)]
pub fn filter_signals<const N: usize>(names: [SignalName; N]) -> FilterPattern {
    FilterPattern(if N == 0 {
        "(?!)".to_owned()
    } else {
        signals_pattern(&names)
    })
}

/// A regular expression in a filter: a string of Rust.
#[diagnostic::on_unimplemented(
    message = "js!: a regular expression in a filter is a Rust string, not `{Self}`",
    label = "not a string",
    note = "Datastar reads a filter without signals, so a `js!` value cannot be one either"
)]
pub trait PatternValue {
    #[doc(hidden)]
    fn pattern(&self) -> &str;
}

impl PatternValue for str {
    fn pattern(&self) -> &str {
        self
    }
}

impl PatternValue for String {
    fn pattern(&self) -> &str {
        self
    }
}

impl PatternValue for Cow<'_, str> {
    fn pattern(&self) -> &str {
        self
    }
}

impl<T: PatternValue + ?Sized> PatternValue for &T {
    fn pattern(&self) -> &str {
        (**self).pattern()
    }
}

/// `include = "pattern"`. Datastar removes a `/` at each end; the empty group `(?:)` keeps it.
#[doc(hidden)]
pub fn filter_pattern<T: PatternValue + ?Sized>(pattern: &T) -> FilterPattern {
    let pattern = pattern.pattern();
    let start = if pattern.starts_with('/') { "(?:)" } else { "" };
    let end = if pattern.ends_with('/') { "(?:)" } else { "" };
    FilterPattern(format!("{start}{pattern}{end}"))
}

/// `{"include": "..", "exclude": ".."}`: JSON, because Datastar evaluates any other text as
/// JavaScript, which a Content Security Policy can forbid.
#[doc(hidden)]
pub fn filter(include: Option<FilterPattern>, exclude: Option<FilterPattern>) -> Js<Filter> {
    let parts: Vec<String> = [("include", include), ("exclude", exclude)]
        .into_iter()
        .filter_map(|(name, pattern)| Some(format!("\"{name}\": {}", json_string(&pattern?.0))))
        .collect();
    Js::new(format!("{{{}}}", parts.join(", ")), Prec::Primary)
}

/// Which running requests Datastar aborts, other than its default: one with the same action
/// and URL.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cancellation {
    /// Also when the element goes away or its attribute sends another request with the same
    /// action: `{requestCancellation: "cleanup"}`.
    Cleanup,
    /// None: `{requestCancellation: "disabled"}`.
    Disabled,
}

/// When Datastar repeats a backend action's request, other than its default: after a network
/// error.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Retry {
    /// After a network error and a 4xx or 5xx answer: `{retry: "error"}`.
    Error,
    /// After a network error and every answer but 204, 3xx and a 200 with HTML, JSON or
    /// JavaScript: `{retry: "always"}`.
    Always,
    /// Never: `{retry: "never"}`.
    Never,
}

/// The form a backend action sends, as a CSS selector: `#` and the escaped id.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormId(String);

/// `form = #name`: the form with a literal id.
#[doc(hidden)]
pub fn form_name(name: &str) -> FormId {
    let mut selector = String::from("#");
    for (index, c) in name.char_indices() {
        // CSS reads a digit at the start, or after a `-` there, as a number, and a lone `-`
        // as a delimiter: https://drafts.csswg.org/cssom/#serialize-an-identifier
        let plain = match c {
            '0'..='9' => index > 0 && &name[..index] != "-",
            '-' => name.len() > 1,
            c => c.is_ascii_alphabetic() || c == '_' || !c.is_ascii(),
        };
        if plain {
            selector.push(c);
        } else {
            selector.push_str(&format!("\\{:x} ", u32::from(c)));
        }
    }
    FormId(selector)
}

/// `form = #(expr)` and `form = #family-(x)`: the form with the id of a value.
#[doc(hidden)]
pub fn form_id<T: JsId + fmt::Display + ?Sized>(id: &T) -> FormId {
    form_name(&id.to_string())
}

/// Datastar's backend actions.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Get,
    Post,
    Put,
    Patch,
    Query,
    Delete,
}

/// `Bool` (or `Any`): the value of `openWhenHidden`.
#[diagnostic::on_unimplemented(
    message = "js!: `openWhenHidden` takes a `Bool`, not `{Self}`",
    label = "a `{Self}` value"
)]
pub trait OptionBool {}

/// `Num` (or `Any`): the value of `retryInterval`, `retryScaler`, `retryMaxWait` and
/// `retryMaxCount`.
#[diagnostic::on_unimplemented(
    message = "js!: `retryInterval`, `retryScaler`, `retryMaxWait` and `retryMaxCount` take a number, not `{Self}`",
    label = "a `{Self}` value",
    note = "`retryInterval` and `retryMaxWait` are milliseconds: `retryInterval = 500`"
)]
pub trait OptionNum {}

impl OptionBool for Bool {}
impl OptionBool for Any {}
impl OptionNum for Num {}
impl OptionNum for Any {}

/// The value of a `payload` or of a field in it.
#[diagnostic::on_unimplemented(
    message = "js!: a `payload` holds values, not `{Self}`",
    label = "a `{Self}` here"
)]
pub trait PayloadValue {}

/// The value of a header.
#[diagnostic::on_unimplemented(
    message = "js!: a header is a `Str`, a `Num` or a `Bool`, not `{Self}`",
    label = "a `{Self}` value"
)]
pub trait HeaderValue {}

impl PayloadValue for Bool {}
impl PayloadValue for Num {}
impl PayloadValue for Str {}
impl PayloadValue for Any {}
impl PayloadValue for Data {}
impl HeaderValue for Bool {}
impl HeaderValue for Num {}
impl HeaderValue for Str {}
impl HeaderValue for Any {}

/// A value in a `payload`. An app function that returns nothing gives `undefined`, which
/// Datastar takes for no payload: it sends every signal. So what may hold a call ends in
/// `?? null` (`a && b` is one of its operands, not a boolean).
#[doc(hidden)]
pub fn payload<K: PayloadValue>(value: Js<K>) -> Js<Data> {
    if matches!(
        value.prec,
        Prec::Assign | Prec::Or | Prec::And | Prec::Postfix
    ) {
        let text = format!("{} ?? null", value.operand(Prec::Postfix));
        Js::new(text, Prec::Assign)
    } else {
        value.retype()
    }
}

/// A value in `headers`.
#[doc(hidden)]
pub fn header<K: HeaderValue>(value: Js<K>) -> Js<Data> {
    value.retype()
}

/// `{"name": value}`.
#[doc(hidden)]
pub fn object<const N: usize>(fields: [(&str, Js<Data>); N]) -> Js<Data> {
    let fields: Vec<String> = fields
        .iter()
        .map(|(name, value)| format!("{}: {}", json_string(name), value.operand(Prec::Assign)))
        .collect();
    Js::new(format!("{{{}}}", fields.join(", ")), Prec::Primary)
}

/// The options of a backend action, in the order they are written.
#[doc(hidden)]
pub struct Options(Vec<String>);

impl Options {
    pub fn new(send: Send) -> Self {
        let mut options = Vec::new();
        match send {
            Send::All => {}
            Send::None => options.push("filterSignals: {include: /^$/}".to_owned()),
            Send::Signals(names) => {
                let include = format!("include: /{}/", signals_pattern(&names));
                // Its default `exclude` drops names that start with `_`, on every level: a
                // listed signal is sent, local names inside it stay out.
                let exclude = if names.iter().any(|name| name.0.starts_with('_')) {
                    r", exclude: /\._/"
                } else {
                    ""
                };
                options.push(format!("filterSignals: {{{include}{exclude}}}"));
            }
            Send::Form(form) => {
                options.push(r#"contentType: "form""#.to_owned());
                if let Some(FormId(selector)) = form {
                    options.push(format!("selector: {}", json_string(&selector)));
                }
            }
            Send::Payload(payload) => options.push(format!("payload: {}", payload.text)),
        }
        Self(options)
    }

    pub fn headers(self, headers: Js<Data>) -> Self {
        self.option("headers", &headers.text)
    }

    pub fn open_when_hidden<K: OptionBool>(self, value: Js<K>) -> Self {
        self.option("openWhenHidden", &value.operand(Prec::Assign))
    }

    pub fn request_cancellation(self, cancellation: Cancellation) -> Self {
        let word = match cancellation {
            Cancellation::Cleanup => r#""cleanup""#,
            Cancellation::Disabled => r#""disabled""#,
        };
        self.option("requestCancellation", word)
    }

    pub fn retry(self, retry: Retry) -> Self {
        let word = match retry {
            Retry::Error => r#""error""#,
            Retry::Always => r#""always""#,
            Retry::Never => r#""never""#,
        };
        self.option("retry", word)
    }

    pub fn retry_interval<K: OptionNum>(self, value: Js<K>) -> Self {
        self.option("retryInterval", &value.operand(Prec::Assign))
    }

    pub fn retry_scaler<K: OptionNum>(self, value: Js<K>) -> Self {
        self.option("retryScaler", &value.operand(Prec::Assign))
    }

    pub fn retry_max_wait<K: OptionNum>(self, value: Js<K>) -> Self {
        self.option("retryMaxWait", &value.operand(Prec::Assign))
    }

    pub fn retry_max_count<K: OptionNum>(self, value: Js<K>) -> Self {
        self.option("retryMaxCount", &value.operand(Prec::Assign))
    }

    fn option(mut self, name: &str, value: &str) -> Self {
        self.0.push(format!("{name}: {value}"));
        self
    }
}

/// `@action("<route>")`, or `@action("<route>", {..})` with the options that are not
/// Datastar's defaults.
#[doc(hidden)]
pub fn backend<R: Route + ?Sized>(action: Action, route: &R, options: Options) -> Js<Stmts> {
    let action = match action {
        Action::Get => "get",
        Action::Post => "post",
        Action::Put => "put",
        Action::Patch => "patch",
        Action::Query => "query",
        Action::Delete => "delete",
    };
    let url = json_string(&format!("{route}"));
    let Options(options) = options;
    let text = if options.is_empty() {
        format!("@{action}({url})")
    } else {
        format!("@{action}({url}, {{{}}})", options.join(", "))
    };
    Js::new(text, Prec::Postfix)
}

/// An argument of an app JS function, from [`Arg::into_arg`].
pub struct CallArg(String);

impl fmt::Debug for CallArg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("CallArg(..)")
    }
}

/// A value passed to an app JS function's parameter of kind `K`: a `js!` value of that
/// kind (or `Any`).
pub trait Arg<K> {
    /// The argument's text.
    fn into_arg(self) -> CallArg;
}

impl<K, V: ArgKind<K>> Arg<K> for Js<V> {
    fn into_arg(self) -> CallArg {
        CallArg(self.operand(Prec::Assign).into_owned())
    }
}

/// A call of an app JS function registered as a Datastar action, `@name(args)`,
/// returning a value of kind `K`.
///
/// Built by the function's stub in the app's `action` module, which
/// [`js_stubs!`](crate::js_stubs!) declares.
pub struct Call<K> {
    text: String,
    kind: PhantomData<fn() -> K>,
}

impl<K> fmt::Debug for Call<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Call(..)")
    }
}

impl<K> Call<K> {
    /// `@name(args)`.
    ///
    /// # Panics
    ///
    /// Unless `name` is a JavaScript identifier (ASCII letters, digits, `_` and `$`, not
    /// starting with a digit).
    pub fn new<const N: usize>(name: &'static str, args: [CallArg; N]) -> Self {
        let bytes = name.as_bytes();
        assert!(
            !bytes.is_empty()
                && !bytes[0].is_ascii_digit()
                && bytes
                    .iter()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$')),
            "action names are JavaScript identifiers"
        );
        let args: Vec<String> = args.into_iter().map(|arg| arg.0).collect();
        Self {
            text: format!("@{name}({})", args.join(", ")),
            kind: PhantomData,
        }
    }
}

/// `@name(args)` as a `js!` value.
#[doc(hidden)]
pub fn call<K: Kind>(call: Call<K>) -> Js<K> {
    Js::new(call.text, Prec::Postfix)
}

/// The argument count of `export function name(..)` in a JS action file, for the checks
/// [`js_stubs!`](crate::js_stubs!) generates: the parameters after the first (Datastar's
/// context), or `None` if no line starts with that export.
///
/// The scan's rule, and the only copy of it: after an optional byte order mark, a line
/// starts with optional whitespace, `export`, whitespace, `function`, whitespace, `name`,
/// optional whitespace and `(`; the first such line wins. Its parameters are split at
/// commas outside `()`, `[]` and `{}`, comments in the list are skipped, and an empty one
/// (after a trailing comma) counts nothing. Other comments and strings are not
/// understood.
#[doc(hidden)]
#[must_use]
pub const fn export_arity(source: &str, name: &str) -> Option<usize> {
    let mut rest = match source.as_bytes() {
        [0xEF, 0xBB, 0xBF, rest @ ..] => rest,
        bytes => bytes,
    };
    // No call per line: in the compiler's `const` interpreter calls are slow and count
    // toward `long_running_const_eval`. The whitespace pattern is `skip_space`'s (and,
    // with line breaks, `count_arguments`'s); keep them in sync.
    loop {
        while let [b' ' | b'\t' | b'\x0B' | b'\x0C', tail @ ..] = rest {
            rest = tail;
        }
        if let [b'e', ..] = rest
            && let Some(params) = export_params(rest, name.as_bytes())
        {
            return Some(count_arguments(params));
        }
        loop {
            match rest {
                [b'\n', tail @ ..] => {
                    rest = tail;
                    break;
                }
                [_, tail @ ..] => rest = tail,
                [] => return None,
            }
        }
    }
}

/// The text after the `(` of `export function name (` at the start of `line`, if the
/// line starts with that.
const fn export_params<'a>(line: &'a [u8], name: &[u8]) -> Option<&'a [u8]> {
    let Some(rest) = strip_prefix(line, b"export") else {
        return None;
    };
    let after = skip_space(rest);
    if after.len() == rest.len() {
        return None;
    }
    let Some(rest) = strip_prefix(after, b"function") else {
        return None;
    };
    let after = skip_space(rest);
    if after.len() == rest.len() {
        return None;
    }
    let Some(rest) = strip_prefix(after, name) else {
        return None;
    };
    match skip_space(rest) {
        [b'(', params @ ..] => Some(params),
        _ => None,
    }
}

/// The parameters in `params` (the text after the `(`) up to the closing `)`, less the
/// context.
const fn count_arguments(mut params: &[u8]) -> usize {
    let mut depth = 0_usize;
    let mut count = 0_usize;
    let mut filled = false;
    while let [byte, rest @ ..] = params {
        params = rest;
        match *byte {
            // A comment (Prettier puts one after a trailing comma) is no parameter.
            b'/' if matches!(params, [b'/', ..]) => {
                while let [byte, rest @ ..] = params {
                    params = rest;
                    if *byte == b'\n' {
                        break;
                    }
                }
            }
            b'/' if matches!(params, [b'*', ..]) => {
                params = params.split_at(1).1;
                loop {
                    match params {
                        [b'*', b'/', rest @ ..] => {
                            params = rest;
                            break;
                        }
                        [_, rest @ ..] => params = rest,
                        [] => break,
                    }
                }
            }
            b'(' | b'[' | b'{' => {
                depth += 1;
                filled = true;
            }
            b')' | b']' | b'}' if depth == 0 => break,
            b')' | b']' | b'}' => depth -= 1,
            b',' if depth == 0 => {
                if filled {
                    count += 1;
                }
                filled = false;
            }
            b' ' | b'\t' | b'\n' | b'\r' | b'\x0B' | b'\x0C' => {}
            _ => filled = true,
        }
    }
    if filled {
        count += 1;
    }
    count.saturating_sub(1)
}

/// `text` without its leading whitespace (other than line breaks).
const fn skip_space(mut text: &[u8]) -> &[u8] {
    while let [b' ' | b'\t' | b'\x0B' | b'\x0C', rest @ ..] = text {
        text = rest;
    }
    text
}

const fn strip_prefix<'a>(text: &'a [u8], prefix: &[u8]) -> Option<&'a [u8]> {
    if text.len() < prefix.len() {
        return None;
    }
    let mut index = 0;
    while index < prefix.len() {
        if text[index] != prefix[index] {
            return None;
        }
        index += 1;
    }
    Some(text.split_at(prefix.len()).1)
}

/// The type of a field of a [`derive(Signals)`](crate::Signals) struct, and its kind.
#[diagnostic::on_unimplemented(
    message = "`derive(Signals)` does not support `{Self}`",
    label = "not a signal type",
    note = "signal fields are `bool`, integers up to 32 bits, `i64`, `f64`, `String`, `&'static str` or `Cow<'static, str>`; use `String` with `\"\"` for none"
)]
pub trait SignalType: sealed::SealedSignalType {
    /// The kind of the signal.
    type Kind: Kind;

    /// Writes the value as JSON (strings with `;` as `\u003b`).
    ///
    /// # Errors
    ///
    /// If the formatter fails.
    fn write_json(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result;
}

impl SignalType for f64 {
    type Kind = Num;

    /// `null` for a number that is not finite: signals are JSON.
    fn write_json(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_finite() {
            f.write_str(ToJs::to_js(self).text())
        } else {
            f.write_str("null")
        }
    }
}

macro_rules! signal_type {
    ($($ty:ty => $kind:ty),* $(,)?) => {$(
        impl SignalType for $ty {
            type Kind = $kind;

            fn write_json(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(ToJs::to_js(self).text())
            }
        }
    )*};
}

signal_type! {
    bool => Bool,
    i8 => Num,
    i16 => Num,
    i32 => Num,
    i64 => Num,
    u8 => Num,
    u16 => Num,
    u32 => Num,
    String => Str,
    &str => Str,
    Cow<'_, str> => Str,
}

/// The kinds of a patch field and its declared signal agree.
#[diagnostic::on_unimplemented(
    message = "`derive(Signals)`: this patch field is a `{Self}`, the signal is a `{K}`",
    label = "a `{Self}` field",
    note = "a patch field has the kind of the signal it sets (the field's type in the declaring struct)"
)]
pub trait PatchKind<K> {}

impl PatchKind<Bool> for Bool {}
impl PatchKind<Num> for Num {}
impl PatchKind<Str> for Str {}
// Never a signal's kind: these impls only keep rustc from inferring the signal's kind
// from the field's, so a mismatch is reported with the message above.
impl PatchKind<Any> for Bool {}
impl PatchKind<Any> for Num {}
impl PatchKind<Any> for Str {}

/// The check `#[signals(patch)]` generates per field: `T` is the field's type, `signal`
/// the declared signal of the same name.
#[doc(hidden)]
pub const fn patch_field<T: SignalType + ?Sized, S: AsSignal>(signal: &S)
where
    T::Kind: PatchKind<S::Kind>,
{
    let _ = signal;
}

/// One field of a [`derive(Signals)`](crate::Signals) struct's JSON object, for the
/// generated `Display`: `(&FieldValue(&self.x)).write_field(f, prefix)`. A field of a
/// supported type writes through [`WriteField`]; for any other type the method resolves
/// to [`WriteNothing`] (one autoref further), so the derive reports an unsupported type
/// once, at the signal constant or the patch check, not again in `Display`.
#[doc(hidden)]
pub struct FieldValue<'a, T: ?Sized>(pub &'a T);

#[doc(hidden)]
pub trait WriteField {
    fn write_field(&self, f: &mut fmt::Formatter<'_>, prefix: &str) -> fmt::Result;
}

impl<T: SignalType + ?Sized> WriteField for FieldValue<'_, T> {
    fn write_field(&self, f: &mut fmt::Formatter<'_>, prefix: &str) -> fmt::Result {
        f.write_str(prefix)?;
        self.0.write_json(f)
    }
}

#[doc(hidden)]
pub trait WriteNothing {
    fn write_field(&self, _f: &mut fmt::Formatter<'_>, _prefix: &str) -> fmt::Result {
        Ok(())
    }
}

impl<T: ?Sized> WriteNothing for &FieldValue<'_, T> {}
