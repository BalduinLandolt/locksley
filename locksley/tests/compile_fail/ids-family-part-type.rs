// A hole holds an integer type (up to 64 bits) or `&'static str`: anything else is reported
// at the type, with the way out for an id built from data.
#![allow(dead_code)]

mod id {
    locksley::ids! {
        owned-(String),
        float-(f64),
        wide-(i128),
        boolean-(bool),
        fine-(i64),
    }
}

fn main() {
    let _ = id::fine__(1);
}
