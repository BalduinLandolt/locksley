# 0012. JS action stubs declared with `js_stubs!`, checked by a text scan

Status: accepted (2026-12-20); supersedes [0008](0008-js-functions-from-files.md)

## Context

Logic that does not fit `js!` (0007) is a JS function registered as a Datastar action
and called as `@name(..)`. 0008 generated its Rust stub in the app's `build.rs` with
`locksley-build`, which parsed the JS files with oxc and read the kinds from JSDoc. That
cost a build script, a crate on oxc with exact pins and an MSRV that constrained
Locksley's, and about 1,460 lines of code, for an app with a handful of small functions
that change rarely (in the app Locksley came from: 18 functions, 2 changes in 93
commits).

## Decision

- An app declares its stubs in Rust, one `js_stubs!` per JS file in a module `action`:
  `fn name(arg: Kind, ..) -> Kind;` per function, the name as in JS. An argument's kind
  is `Bool`, `Num`, `Str` or `Any`; the return kind one of those or `Stmts`; without
  `->` the function returns statements. Only doc comments go on a line.
- The file's path is resolved like `include_str!`'s, relative to the file with the
  macro call. The macro reads no files: each stub's check is a `const` item that runs
  `locksley::js::export_arity` on `include_str!` of the file, so rustc tracks the file
  and a missing file is rustc's error. The path is read once more per macro call, so
  this holds without stub lines too; an empty `js_stubs!` of an existing file is
  accepted, it declares nothing.
- The scan (the only copy of the rule): a line starts with `export function name(`
  (whitespace allowed between the words and before `(`); the arguments are the
  parameters after the first (Datastar's context), split at top-level commas with
  `()`, `[]`, `{}` nesting; comments in the parameter list are skipped; a trailing comma
  counts nothing; no parameter at all is zero arguments; a byte order mark is skipped;
  the first match wins. A stub whose export is not found, or has another count, is a
  compile error at the stub's name.
- A name is a Rust identifier `js!` can call: ASCII, not a keyword (also `gen`), not
  `_`, not one of Datastar's actions (`BACKEND_ACTIONS`, `OTHER_DATASTAR_ACTIONS` in
  `locksley_syntax::js`). `clipboard`, `fit` and `intl` are no longer reserved.
- `locksley-build`, its fixture crate and the oxc dependency are removed. Its 0.0.1 on
  crates.io is yanked by the maintainer.

## Consequences

- Calls are unchanged: an unknown function, a wrong arity or a wrong argument kind is a
  rustc error in the template; a stub nothing calls is `dead_code`. A stub written by
  hand stays valid.
- The scan is a best effort, not a JS parser. It does not see: exports in block comments
  or template literals (found), commas and brackets in strings or regular expressions in
  default values (counted), rest parameters (one argument), default exports, an export
  broken over lines before `(` or with a comment between its words, line ends other
  than `\n` and `\r\n`, non-ASCII whitespace. The book lists them; each has a test case.
- Nothing checks the kinds against the JS, the file's syntax, a second export of a
  name, that the entry module registers the file (the failure is Datastar's
  `UndefinedAction` at run time), or an export without a stub.
- The scan runs in the compiler's `const` interpreter: about 70 ms per stub per 100 KB
  of file, and rustc's `long_running_const_eval` stops it near 2 MB. Action files are
  small; a bundle is not an action file.
- Paths from nested modules are long (`"../../static/js/actions/menu.js"`).
- Locksley's MSRV is no longer held by oxc (#11).
