#![allow(dead_code)]

use locksley::Signals;
use serde::Serialize;

#[derive(Serialize, Signals)]
#[serde(rename_all = "camelCase")]
struct PageSignals {
    new_title: String,
}

#[derive(Serialize, Signals)]
struct OtherSignals {
    #[serde(rename = "title")]
    new_title: String,
}

/// A field the serialised signals would leave out.
#[derive(Serialize, Signals)]
struct SkippedSignals {
    #[serde(skip_serializing_if = "String::is_empty")]
    title: String,
}

fn main() {}
