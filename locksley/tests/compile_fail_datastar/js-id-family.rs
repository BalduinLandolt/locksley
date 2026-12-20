// Id families in `js!`: a misspelled shape, the holes, and the errors of the check.
use locksley::js;

mod id {
    locksley::ids! { task-(i64), row-(&'static str)-(i64) }
}

mod action {
    use locksley::js::{Arg, Call, Stmts, Str};

    pub fn focusId(id: impl Arg<Str>) -> Call<Stmts> {
        Call::new("focusId", [id.into_arg()])
    }
}

fn main() {
    let _ = js! { @focusId(#tsk-(1)) };
    let _ = js! { @focusId(#task-(1)-(2)) };
    let _ = js! { @focusId(#task-("x")) };
    let _ = js! { @focusId(#task-()) };
    let _ = js! { @focusId(# "task"-(1)) };
    let _ = js! { @focusId(#Task-(1)) };
    let _ = js! { @focusId(#task-(1)(2)) };
}
