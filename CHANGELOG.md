# Changelog

## Unreleased

## [0.0.5](https://github.com/BalduinLandolt/locksley/compare/locksley-v0.0.4...locksley-v0.0.5) - 2027-01-01

### Added

- *(syntax)* [**breaking**] fixes for literal ids, classes and id references
- [**breaking**] check class and id names with `_`
- *(js)* [**breaking**] filters for data-json-signals and signal patches
- *(cli)* locksley migrate
- *(syntax)* [**breaking**] find Maud's templates and read their names
- *(syntax)* a lint for a filter that lets nothing through
- *(syntax)* a lint for a signal patch filter on its own
- *(syntax)* [**breaking**] the registry marks the lints that only the CLI runs
- *(cli)* locksley check --strict-html
- *(cli)* locksley list
- *(syntax)* [**breaking**] the lint registry says which lints have a fix

### Fixed

- *(maud)* [**breaking**] render Maud's ToHtml before Display
- *(syntax)* keep a class behind a data- name apart from it
- *(syntax)* an `allow` directly before the attribute covers every lint
- *(macros)* no false `dead_code` warnings on Rust 1.88
- *(cli)* know the obsolete `onshow` in HTML
- *(cli)* know `onshow` and `ondragexit` in SVG

### Other

- *(js)* cover a request header with an app function's value
- *(book)* answer a Datastar request with Html
- *(syntax)* record the hash of the Datastar bundle
- decisions and docs for migrate
- compare the tables of HTML names with the standards monthly
- *(examples)* a bookshop on axum
- decisions and docs for cli-list

## [0.0.4](https://github.com/BalduinLandolt/locksley/compare/locksley-v0.0.3...locksley-v0.0.4) - 2026-12-30

### Added

- *(syntax)* [**breaking**] make the canonical-form errors lints
- *(js)* [**breaking**] send a list of signals with a backend action
- *(js)* [**breaking**] add the backend action `@query`
- *(js)* [**breaking**] add payload and headers to the backend actions
- *(js)* [**breaking**] add the cancellation and retry tuning options
- *(locksley)* [**breaking**] make typed routes part of the feature `axum`
- *(cli)* locksley check with locksley.toml and lint levels
- *(syntax)* [**breaking**] a fix for misplaced ids and classes
- *(syntax)* lints with a registry and suppression comments
- *(syntax)* [**breaking**] reject `data-on:interval` and a misplaced nonce
- *(cli)* locksley check --fix
- *(fmt)* overflow the last attribute value that spans lines
- *(fmt)* keep the space before a `.` in a `data-` name

### Fixed

- *(js)* [**breaking**] write infinite and NaN numbers as JavaScript does
- *(syntax)* leave alone the templates of files that import Maud's html!
- *(syntax)* no help suggests a rejected form on animated values
- *(syntax)* report a string suffix that stops the parse
- *(syntax)* report a suffixed string in `js!` in the check pass
- *(syntax)* suggest a valid form for signals in animated values
- *(fmt)* [**breaking**] explain reserved prefixes, require proc-macro2 1.0.113
- *(syntax)* [**breaking**] reject a suffix on a string literal
- *(datastar)* help on js! values of other attributes compiles
- *(macros)* [**breaking**] read the js_stubs! path without stub lines

### Other

- *(syntax)* move the template finder from fmt to syntax
- decisions and docs for cli-checks-b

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
