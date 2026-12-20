// A hole holds a value.
use locksley::html;

mod id {
    locksley::ids! { task-(i64), user-(i64)-access }
}

fn main() {
    let _ = html! {
        div #task-() {}
        label for=#user-()-access {}
        p aria-labelledby=(#task-(1) #user-()-access) {}
    };
}
