// Errors in the id families of `ids!`: one error per entry, at the entry.
#![allow(dead_code)]

mod id {
    locksley::ids! {
        task-(),
        task(i64),
        (i64)-task,
        a-(i64)(i64),
        a-(i64)-(i64)-(i64)-(i64)-(i64),
        task-(42),
        task-(i64),
        task-(u32),
        task-(&str),
        task-(&'a str),
        "task"-(i64),
        Task-(i64),
        task--(i64),
        task-(i64)-,
        good-(i64),
    }
}

fn main() {
    let _ = id::good__(1);
}
