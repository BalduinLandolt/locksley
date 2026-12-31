# locksley-cli

The `locksley` command line tool for [Locksley](https://github.com/BalduinLandolt/locksley)
templates. `locksley fmt` formats the templates in Rust sources; `locksley check` reports
errors and lints in them and fixes some (`--fix`); `locksley list` lists their classes, ids,
signals and Datastar attributes; `locksley migrate` converts templates written for Maud 0.28.

```sh
cargo install locksley-cli
locksley fmt src
locksley fmt --check src
locksley check -D warnings src
locksley check --fix src
locksley check --strict-html src
locksley list ids src
locksley migrate src/books.rs:12
locksley migrate --write src/books.rs
```

Licensed under MIT or Apache-2.0, at your option. Locksley is derived from
[Maud](https://github.com/lambda-fairy/maud); see NOTICE.
