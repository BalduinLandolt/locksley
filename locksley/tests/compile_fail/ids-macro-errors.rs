// Errors in `ids!`: a name outside the rule, a quoted name, a duplicate, an attribute.
mod id {
    locksley::ids! {
        good,
        Bad_name,
        _bad,
        "quoted",
        good,
        #[allow(dead_code)]
        other,
    }
}

fn main() {
    let _ = id::GOOD;
}
