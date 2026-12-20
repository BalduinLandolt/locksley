// A family's function must return an `Id`, also in `js!`: a hand-written one returning a
// `String` (which `js!` ids would accept) is rejected.
use locksley::js;

mod id {
    pub fn task__(n: i64) -> String {
        format!("task-{n}")
    }
}

mod action {
    use locksley::js::{Arg, Call, Stmts, Str};

    pub fn focusId(id: impl Arg<Str>) -> Call<Stmts> {
        Call::new("focusId", [id.into_arg()])
    }
}

fn main() {
    let _ = js! { @focusId(#task-(1)) };
}
