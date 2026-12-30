// The value traits of the `js!` kinds are sealed: an app type cannot implement them, by
// value or by reference.
use locksley::{
    Output,
    datastar::{AriaValue, AttrValue, ConditionValue, FilterValue, StatementValue, TextValue},
};

struct Mine;

struct ByReference;

impl StatementValue for Mine {
    fn write_value(&self, _: &mut Output) {}
}

impl ConditionValue for Mine {
    fn write_value(&self, _: &mut Output) {}
}

impl ConditionValue for &ByReference {
    fn write_value(&self, _: &mut Output) {}
}

impl TextValue for Mine {
    fn write_value(&self, _: &mut Output) {}
}

impl AttrValue for Mine {
    fn write_value(&self, _: &mut Output) {}
}

impl FilterValue for Mine {
    fn write_value(&self, _: &mut Output) {}
}

impl AriaValue for Mine {
    fn write_value(&self, _: &mut Output) {}
}

fn main() {}
