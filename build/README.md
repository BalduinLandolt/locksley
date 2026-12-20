# locksley-build

A build-script helper for [Locksley](https://github.com/BalduinLandolt/locksley): it reads
an application's JavaScript action files and generates Rust stubs, so `js!` calls to those
actions are checked at compile time. Use it as a build-dependency next to the
[`locksley`](https://crates.io/crates/locksley) crate with its `datastar` feature.

Licensed under MIT or Apache-2.0, at your option.
