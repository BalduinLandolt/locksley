# Why Locksley

Maud makes HTML templates part of Rust: a template is checked by the compiler, splices
are escaped, and the result is a value. What Maud does not check is the text inside a
template: class names, ids, the attributes that refer to ids, and the attributes and
expressions of a front-end library such as Datastar. In a real web application those are
where mistakes hide, and the workarounds are noisy:

- class names written as generated constants, so views read
  `div.(class::BOOK_LIST).(class::WIDE_ONLY)`;
- element ids as unchecked strings, although server patches target them;
- Datastar attribute names written by hand and checked in tests against a table, because
  Maud cannot take an attribute name from a Rust value;
- Datastar expressions built from combinator functions that are safe but hard to read.

Locksley is Maud with those checks. Literal classes and ids are checked constants,
id-reference attributes take ids, and with the feature `datastar` every `data-*` name
and value is checked against Datastar 1.0.5.

## Close to Maud on purpose

Locksley starts from Maud 0.28's code but is an independent library: no upstream sync,
no promise that Maud templates or implementations of Maud's traits keep working. The
syntax stays close to Maud because that is what people and coding agents know. Where
Locksley departs, it is to remove an ambiguity or an unchecked string (ids and classes
before named attributes, id lists in parentheses, no string Datastar values).

## Strict about names, permissive about values

Locksley is strict about the syntax and the names it can check: those are compile
errors. It is permissive about values that adopters need (they compile, safely escaped).
A project opts into more strictness: the feature [`strict-values`](../reference/strict-values.md)
for value checks that need types, which only an application enables, and the lints of
[`locksley check`](../reference/checking.md) with levels per project.

## Checks where you work

Every check surfaces in `cargo check` and rust-analyzer, not only in tests. The macro
reads no files: the app generates its `class` module from its CSS and declares the stubs
for its JS functions (rustc reads the JS files they are checked against), so the
compiler checks the template against what exists. A name nothing uses is a `dead_code`
warning, so dead CSS classes, ids, signals and JS functions stay visible.

One parser (`locksley-syntax`) serves the macro, the formatter and the CLI. It recovers
from syntax errors, so rust-analyzer keeps working inside a template with a typo, and it
prints losslessly, so the formatter changes only whitespace.

## Written for agents too

Coding agents write a large share of templates, and they bring Maud's and React's
habits. Locksley turns those habits into errors with the fix: each error names the
problem, the valid options and an example, and there is one form per thing.
[Coming from Maud](../reference/coming-from-maud.md) lists them, and `llms.txt` points
there first.

## Not doing

No angle-bracket syntax, no control flow as components, no client-side reactivity, no
islands, no WebAssembly. Maud's `@if`, `@for`, `@match` and `@let` stay, and whitespace
between text and splices works as in Maud.

## The name

Maud is named after Maud Pie from *My Little Pony*, and its FAQ notes that it does not
refer to Tennyson's poem "Maud", though people keep bringing that up. Locksley is one of
those people: from Tennyson's "Maud" it is a short step to his "Locksley Hall", and from
there to Robin of Locksley. A misreading of Maud, which is what this library is.
