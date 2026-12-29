# Changelog

## Unreleased

## [0.0.3](https://github.com/BalduinLandolt/locksley/compare/locksley-v0.0.2...locksley-v0.0.3) - 2026-12-29

### Added

- [**breaking**] check what goes into script and style
- *(syntax)* [**breaking**] allow only harmless properties in data-bind __prop
- *(js)* [**breaking**] form mode and retry for backend actions
- *(syntax)* [**breaking**] reject splices in values animating a URL attribute
- *(syntax)* [**breaking**] reject URL attributes as data-attr: keys
- *(datastar)* [**breaking**] locksley::datastar::VERSION
- *(js)* add `evt.repeat` and `evt.isComposing`
- *(macros)* report unused local signals of derive(Signals)

### Fixed

- [**breaking**] keep a leading newline in textarea and pre
- *(syntax)* end an id name in js! at a `:`
- accept a reference to a route where a route is accepted
- *(js)* name the right risk of signals in a GET
- *(syntax)* recover from leftover tokens inside Rust code
- *(fmt)* reject output that only rustc fails to lex
- *(syntax)* [**breaking**] keep the source between - and a number in values
- *(syntax)* keep the source between - and a number in names
- *(fmt)* use Rust's definition of whitespace between tokens
- *(fmt)* keep a `.` after an integer from forming a float

### Other

- decisions and docs for raw-text-escaping
- *(datastar)* [**breaking**] seal the js! value traits, blanket reference impls
- correct the crate metadata and READMEs
- read the docs.rs features from locksley/Cargo.toml
- *(js)* [**breaking**] define members and reserved words once
- lower the minimum supported Rust version to 1.88 (was 1.94)

## [0.0.2](https://github.com/BalduinLandolt/locksley/compare/locksley-v0.0.1...locksley-v0.0.2) - 2026-12-20

### Added

- [**breaking**] remove locksley-build in favour of js_stubs!
- *(locksley)* js_stubs! declares checked JS action stubs
- *(locksley)* element ids and id references take only ids
- *(locksley)* checked URL attributes and srcdoc as a body
- *(locksley)* attribute values are text, checked attribute names
