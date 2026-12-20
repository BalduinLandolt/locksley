//! No raw text reaches a `Js` value: the traits whose methods hand text to one are
//! sealed, and there is no constructor from text or precedence to name.

use core::fmt;

use locksley::js::{AsSignal, SignalType, Str};

/// A fake signal whose name would inject code after `$`.
struct Fake;

impl AsSignal for Fake {
    type Kind = Str;

    fn signal_name(&self) -> &'static str {
        "x; fetch('/steal')"
    }
}

/// A fake field type whose JSON would be code.
struct Raw;

impl SignalType for Raw {
    type Kind = Str;

    fn write_json(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("alert(1)")
    }
}

fn main() {
    let _ = locksley::js::fixed::<Str>("alert(1)", locksley::js::Prec::Primary);
}
