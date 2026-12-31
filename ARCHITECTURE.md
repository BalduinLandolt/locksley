# Architecture

This document describes the high-level structure of Locksley: where things are and what
must stay true. User documentation is the book (`book/`); decisions and their reasons
are in `docs/decisions/`.

## Bird's-eye view

A template is Rust tokens inside `html! { .. }`. The proc macro parses them into an
AST, runs the check pass, and generates Rust that writes the HTML into a `String`:

```
tokens -> parse (locksley-syntax) -> check (locksley-syntax) -> codegen (locksley-macros)
       -> Rust that calls the runtime (locksley)
```

Most checks are not done by the macro itself. A literal class `.book-list` becomes a
reference to `class::BOOK_LIST`, `#page-title` to `id::PAGE_TITLE`, a Datastar value to
a call bounded by a value trait, `@name(..)` in `js!` to a stub `action::name`. rustc
then reports a misspelling, a wrong kind or a wrong arity at the template's span. The
macro reads no files; the app provides the `class` module (from its CSS), the `id`
module (`ids!`), the `signal` module (`derive(Signals)`) and the `action` module
(`js_stubs!`, whose checks read the JS files through `include_str!`).

The same parser serves the tools: the formatter and the CLI parse source text with
trivia (comments, whitespace) and print it back losslessly.

## Crates

```
locksley-cli -> locksley-fmt -> locksley-syntax <- locksley-macros <- locksley
```

- `locksley-syntax` (`syntax/`): AST, parser with error recovery, diagnostics, printer,
  the check pass and every table. A plain library on `proc-macro2`, `syn` and `quote`,
  never on the compiler's `proc_macro`, so tools can use it. No features: callers choose
  the Datastar rules with `CheckOptions::datastar`.
- `locksley-macros` (`macros/`): the macro entry points and code generation. Not used
  directly; `locksley` re-exports it.
- `locksley` (`locksley/`): the runtime (`Html`, `ToHtml`, `Output`, `Id`, escaping,
  `axum`, the Datastar value traits, `js`). It never depends on `locksley-syntax`.
  Generated code refers to it as `::locksley`.
- `locksley-fmt` (`fmt/`): the formatter as a library.
- `locksley-cli` (`cli/`): the `locksley` binary. It also uses `locksley-syntax` directly.
- `locksley-book-tests` (`book-tests/`, unpublished): includes the README and each book
  chapter as a doctest, so `cargo package` never needs `book/`.
- `locksley-generated-tests` (`generated-tests/`, unpublished): property tests over
  `locksley`, `locksley-syntax` and `locksley-fmt`. It has only dev-dependencies, so
  trybuild, the MSRV job and the published manifests never see `proptest` or `html5ever`.
- `locksley-example-axum` (`examples/axum/`, unpublished): a small app for the feature `axum`.
  A later framework feature gets its own app beside it, `locksley-example-<framework>`: CI's
  package and MSRV jobs and `just doc` exclude that pattern
  ([0023](docs/decisions/0023-example-apps.md)).

## Code map

- `syntax/src/parse.rs`, `ast.rs`, `print.rs`, `trivia.rs`: grammar, tree, lossless
  printing. Two modes: macro mode (compiler tokens, no trivia) and tools mode (text
  lexed by `proc-macro2` with span locations, trivia attached).
- `syntax/src/check.rs`, `check/table.rs`: every compile error that is not rustc's
  (naming, ordering, id references, Datastar names, keys and modifiers).
- `syntax/src/check/reorder.rs`: the fix of a misplaced or literal id or class. `diagnostic.rs`:
  `Diagnostic` and `Fix`, whose constructor refuses a fix that would lose a comment.
- `syntax/src/lint.rs`, `lint/`: the lints. `registry.rs`: names, default levels, examples,
  which ones have a fix; `template.rs`, `canonical.rs`, `ids.rs`: the rules; `scope.rs` and
  `expr.rs`: what a name or an expression is, as far as the syntax shows; `suppress.rs`:
  suppression comments.
- `syntax/src/find.rs`: the macro calls in a Rust file, for the formatter and the CLI, whose
  they are (Maud's or Locksley's; `find_with_maud` returns both), and the size limits.
- `syntax/src/names.rs`: the naming rule (`book-list` -> `BOOK_LIST`, `card__title` ->
  `CARD··TITLE`), the id-family
  function names, the id-reference, event handler and URL attribute tables, the SVG
  animation elements and their value attributes, `value_rule` (how an attribute's value is
  checked), `TextContext` (how the text of an element's body is written: HTML, or raw text
  in `script` and `style`), the quoted attribute name rule.
- `syntax/src/url.rs`: the scheme rule for literal URLs (the compile-time copy).
- `syntax/src/datastar.rs`: the Datastar attribute table `DATASTAR`, value kinds,
  `ARIA_BOOLEAN_STATES`, `HARMLESS_PROPERTIES` (what `data-bind` may set with `__prop`).
- `syntax/src/js.rs`: the `js!` grammar, member tables (`EVT_MEMBERS`, ...), reserved
  globals and words, mode rules.
- `macros/src/generate.rs`: `html!` codegen; `js_gen.rs`: `js!` codegen (shared by the
  standalone macro and `attr=js!{ .. }`); `signals.rs`: `derive(Signals)` (with the
  helper constants that report unused local signals);
  `family.rs`: id families; `stubs.rs`: `js_stubs!` (the stub line's grammar and kinds,
  the stub's shape).
- `locksley/src/lib.rs`: runtime and `macro_private` (the functions generated code
  calls); `raw_text.rs`: `Trusted`, `json` and `RawTextValue`, the values that go directly
  into `script` and `style`; `datastar.rs`: value traits; `js.rs`: `Js<K>`, kinds, the members
  (modules `evt`, `el`, `string`), `Signal`, `Call`, `Route`, `export_arity` (the scan
  behind `js_stubs!`).
- `cli/src/analyze.rs`: everything found in one file, in file offsets; `items.rs`: what `syn`
  says about the Rust code around a macro (scopes, `local_signal_deserialized`); `config.rs`:
  `locksley.toml`; `check.rs`: levels and exit status; `report.rs`: text and JSON; `fix.rs`:
  `--fix`; `html.rs`, `html/*.txt`: the lint `unknown_element_or_attribute` and its tables of
  HTML, SVG and ARIA names; `list.rs`: `locksley list`; `elements.rs`: the walk over the
  elements of a template that the commands use; `calls.rs`: the templates of a file with those
  nested in them.
- `cli/src/migrate.rs`: `locksley migrate`, selection and report; `migrate/convert.rs`: one
  template through the fixes; `differences.rs`: what renders differently in both libraries;
  `order.rs`: whose code runs earlier than before.
- `fmt/src/layout.rs`: the printer's layout rules; `verify.rs`: the self-check;
  `joins.rs`: the glued tokens that only rustc's lexer rejects; `comments.rs`: what
  whitespace and a comment are.

Where to change X:

- **A Datastar attribute or modifier:** `DATASTAR` in `syntax/src/datastar.rs`, then
  `syntax/tests/datastar_table.rs` compares it with the facts of the pinned release
  (`syntax/tests/data/datastar.facts`, from `just datastar-extract <version>`).
- **A property for `__prop`:** `HARMLESS_PROPERTIES` in `syntax/src/datastar.rs`, whose doc
  says what qualifies, and the table in `book/src/reference/datastar.md` (a test compares
  them).
- **A `js!` member** (`evt.*`, `el.*`, string method): its name and arity in the tables of
  `syntax/src/js.rs`, and a function of the same name, which writes its text and whose
  return type is its kind, in the module `evt`, `el` or `string` of `locksley/src/js.rs`.
  Codegen emits the path, so a row without a function fails only where a template uses
  the member: use each one in the test `members` of `locksley/tests/js.rs`. The book
  lists the members in `book/src/reference/js.md`.
- **An option of the backend actions** (`form`, `retry`): `backend_options` in
  `syntax/src/js.rs` (name, values, what excludes what; the check and codegen both use its
  result) and a method of `Options` in `locksley/src/js.rs` (its JavaScript text).
  `extract_facts` in `syntax/tests/datastar_table.rs` asserts that the bundle has it, and
  that `BACKEND_ACTIONS`, `DATASTAR_HEADERS` and the default filter of the signals are the
  bundle's. The parser and the formatter take any `name` or `name = value`, where the value
  may be an object (`JsObject`, which knows nothing of the actions). The book lists the options in
  `book/src/reference/js.md`.
- **What a filter of signals may say** (`include`, `exclude`): `filter_parts` in `syntax/src/js.rs`
  (the check and codegen both use its result) and `filter` in `locksley/src/js.rs` (its JSON).
  `extract_facts` asserts how the bundle turns a string into a `RegExp`.
- **Template or `js!` syntax:** also the generators in
  `generated-tests/tests/generated/templates.rs`, or the round trips do not cover it.
- **A formatter rule:** `fmt/src/layout.rs`, a case in `fmt/tests/rules.rs`, re-bless
  the corpus, and the book's "Formatting" chapter.
- **A check (compile error):** `syntax/src/check.rs`, a trybuild case under
  `locksley/tests/compile_fail*/`, a case in `syntax/tests/check.rs`.
- **A lint:** a row in `syntax/src/lint/registry.rs` (its examples are tested), the rule in
  `template.rs`, `canonical.rs` or `ids.rs` (in `cli/src/items.rs` for a Rust item), cases in
  `syntax/tests/lint.rs`. A lint that only the CLI runs has `.cli_only()` in the row and its
  cases in `cli/tests/check.rs`. With a fix: `.fixable()` in the row; `cli/tests/check.rs` fixes
  the example. Then `LOCKSLEY_BLESS=1 cargo nextest run -p locksley-book-tests lint_reference`
  writes the book's chapter "Lints". If "Coming from Maud" has a row for the rule, mark it
  **lint**.
- **An HTML, SVG or ARIA name:** a line in `cli/src/html/*.txt`, with its source if the
  packages that the header names do not have it.
- **What `migrate` converts:** a fix on the error or lint, in `syntax/src/check.rs` (one that writes
  a name nothing checks is `unchecked`), and a form in `cli/tests/migrate/same.rs`. A form that
  renders differently: `cli/src/migrate/differences.rs`, a function in
  `cli/tests/migrate/differs.rs`, and the table "Same code, other HTML" in "Coming from Maud".
- **An id-reference, event handler or URL attribute:** the tables in `syntax/src/names.rs`.

## Invariants

- `locksley-syntax` never depends on `proc_macro`. Inside the proc macro, parse with
  `parse_tokens`, never `parse_str`.
- Lossless printing: every token the parser consumes stays in the AST and leaves keep
  their trivia, so `print(parse_str(s)) == s` (`syntax/tests/round_trip.rs`).
- The parser reads Rust code in a template or in `js!` with `parse::rust_code`, not with a
  plain `input.parse()`: `syn` reports tokens left in a nested group (`a[b c]`) only at the
  end of the whole input, where recovery would lose the template. When that happens,
  `parse::parse_recovering` parses the input a second time, in which `rust_code` finds them;
  a valid template is parsed once. The one exception is `rust_chain` in `js.rs`: it finds the
  end of a chain with plain parses, then parses the chain's tokens on their own with
  `syn::parse2`, which reports what they left (`x.f::<[u8; a b]>()`). Plain parses without
  that `parse2` lose the template.
- Semantic checks live in `check`, never in the parser: the formatter must parse and
  format templates that do not compile. The parser accepts ids, classes and attributes
  in any order and an id list on any attribute; `check` rejects what is wrong.
- A `check` rule is a compile error, a lint has a level: lints live in `lint` (or
  `cli/src/items.rs`), never in `check`, and a rule about spelling or values starts as a lint
  ([0021](docs/decisions/0021-cli-check.md)). A lint that guesses prefers a miss to a false
  report.
- `locksley list` says when a name can be missing (exit status 2) and that its counts can be
  too low ([0026](docs/decisions/0026-cli-list-and-strict-html.md)). The kinds of the signal
  types in `cli/src/items.rs` are a copy of the impls of `SignalType`; `cli/tests/list.rs`
  compares them.
- `check --fix` never writes a name that nothing checks (`Fix::unchecked`; only `migrate` applies
  those), never loses a comment or a token, never adds an error that `check`
  sees, and is done when
  a second run changes nothing (`cli/tests/check.rs`).
- One place per rule: the naming rule, the family function-name scheme, the
  id-reference, event handler, URL and SVG animation tables, `value_rule` and the quoted
  attribute name rule in `names`, with the test for an unchecked name
  (`is_unchecked_attribute`); the error on a string literal with a suffix (`"a"b`), for
  templates, `js!` and the path of `js_stubs!`, in `check::string_suffix`; the Datastar table, the harmless properties and the version in
  `datastar`
  (`locksley::datastar::VERSION` is read from it through the hidden macro
  `datastar_version!`); the `js!` grammar,
  reserved words, modes, the backend actions' options and the members' names and arities
  in `js`, the members' text and
  kinds in the functions of `locksley::js::{evt, el, string}`; what counts as a JS export
  and its arguments in `locksley::js::export_arity`; the stub line and the stub's shape in
  `macros/src/stubs.rs`. Nothing else duplicates them.
- No raw text reaches a `Js`: its constructor is private and every hidden constructor
  the macro calls takes a typed value. The traits that hand text to a `Js`
  (`AsSignal`, `SignalType`) are sealed. `Js` text comes only from `js!`'s grammar,
  JSON of Rust values (`;` written as `\u003b`), checked signal names, routes and
  stubs. (`json(..)` trusts `serde_json`: a hand-written `Serialize` that imitates its private
  `RawValue` can write any text, in a `script` as well.) `compile_fail_datastar/js-sealed.rs` pins this.
- Where the check reported an error, codegen emits `::locksley::js::error` of a kind
  that satisfies every rule, so the check's message stays the only one.
- Literal classes and ids generate one `const _: () = check_class(class::X, "x");` item
  each, first in the expansion; the rendered text stays the literal, so static templates
  stay constants. A `let _ = class::X;` follows each: rustc 1.88 (the MSRV) reports a
  constant that only a `const _` uses as `dead_code`.
- The two escape functions (`locksley/src/escape.rs`, `macros/src/escape.rs`) are kept
  in sync.
- The URL scheme rule has two copies, kept in sync: `locksley_syntax::url::is_allowed_url`
  (literals, at compile time) and `locksley::macro_private::url_allowed` (every other
  value, when rendering; the runtime never depends on `locksley-syntax`). A block of only
  literals is joined and checked as a literal (`url::literal_text`), so it stays const.
  Both run the cases of `syntax/tests/data/url_cases.rs`. The diagnostic's scheme list is
  `url::ALLOWED_SCHEMES`. The replacement `about:invalid#locksley` is a constant in the
  runtime only.
- The stub `js_stubs!` expands to must match what `js!` expands `@name(..)` to:
  `action::name(args)` returning a `Call<K>`, each argument bounded by `Arg<K>`.
- The formatter changes only whitespace between template tokens and where comments sit.
  It never adds, removes or reorders a token, never touches bytes outside the replaced
  `{ .. }` groups, keeps every comment and prints Rust inside templates verbatim. Every
  result is checked (it parses, has the same tokens and comments, formats to itself);
  when the check fails the template is left unchanged.
- The self-check lexes with `proc-macro2`'s fallback lexer, which accepts some text that
  rustc rejects. It guarantees that the printer adds no such text: the literals are those
  of the input, and `fmt/src/joins.rs` rejects each join of two tokens that rustc's lexer
  rejects (`0x1.(x)`, `a#b`, `#"a"`, `##`), unless the input has it too. It does not
  guarantee that the output compiles: a malformed literal of the input (`1e`)
  stays. In Rust fragments the operators must stay joined or apart as in the input (`. .`
  and `..` are different tokens). In template syntax the spacing of punctuation is not
  compared: the printer changes it, and the parse check catches a change that matters.
  `joins.rs` repeats rules of the printer's `Code::push` on purpose, so that a mistake in
  one shows in the other.
- Whitespace between tokens is what Rust treats as such, `comments::is_whitespace`, never
  `char::is_whitespace`. The fallback lexer also skips characters like U+00A0; a template
  with one is reported.
- Attribute values are text: every splice inside a named attribute's value, a class
  splice and an element id (`#(expr)`, `#{ .. }`) goes through `macro_private::attr_text`
  (bound `AttributeValue`, `Display`), never `render_to!`; `#(expr)` also goes through
  `id_value` (bound `IdValue`: an `Id` under `strict-values`).
  `compile_fail/attr-markup-value.rs`, `compile_fail_permissive/attr-markup-element-id.rs`
  and `compile_fail_permissive/attr-markup-block-id.rs` pin the rule. Typed values keep their
  own path, and each can only produce ids or checked values: a family call (`#row-(n)`,
  in templates, `js!` and `id!`) goes through `family_id` (sealed `FamilyId`: only an
  `Id`; `compile_fail/id-family-returns-html.rs`, `id-ref-sealed.rs`); a single id
  reference through the sealed `IdRef` (an `Id`); a list through `IdRefList`, whose
  method yields `&[Id]`; Datastar values through their value traits. Among named
  attributes, URL attributes (`url_value`: `attr_text` plus the scheme check on the
  written bytes; with `strict-values` a typed route, `js::Route`, only; `look_through` finds the route
  behind one or two references, for `js!`'s backend actions too) and `srcdoc`
  (rendered like an element body, then escaped once more by `srcdoc_end`) differ.
- A splice in an element body and in `srcdoc` goes through `macro_private::render_to!`: Locksley's
  `ToHtml`, then Maud's (feature `maud`), then `Display`, picked by method resolution on
  `RenderSplice` ([0025](docs/decisions/0025-maud-to-html.md)). The template's expression is in
  the scope of the macro's `use`, so that `use` names nothing (`as _`): a name would shadow the
  app's. `locksley/tests/app_names.rs` pins it.
- Directly in `script` and `style` (`names::TextContext`, followed by the check and by
  codegen) a splice goes through `macro_private::raw_text` (bound `RawTextValue`: no strings,
  no app types), and a literal is written as it is after the check (escaped in `svg` and
  `math`). The tags that end the element or hide its end tag have two copies, kept in sync:
  `RAW_TEXT_TAGS` in `syntax/src/check.rs` (literals) and `write_code` in
  `locksley/src/raw_text.rs` (`Trusted`, without `<!--`).
  `compile_fail/raw-text-values.rs` and `raw-text-literals.rs` pin the rule.
- Where the HTML parser drops a line break after the start tag
  (`TextContext::drops_leading_newline`: `textarea`, `pre`, `listing`), content that starts
  with one gets a newline in front (0016). The check has two copies, kept in sync:
  `Builder::before_text` in `macros/src/generate.rs` (literals) and
  `macro_private::keep_leading_newline` (rendered values).
- An unused local signal (`_name`) is reported through a private helper constant
  `local_signal_name` that only `signal::_name` uses; this relies on rustc computing
  the liveness of `_` items and only not reporting them (0013).
  `compile_fail_datastar/signals-unused-local.rs` pins it.
- `strict-values` only removes impls. With it the same templates compile or fail; it
  never changes what renders. Libraries built on Locksley must not enable it.

## Testing

- **trybuild** (`locksley/tests/compile_fail*/`, `pass_*/`):
  every error message, pinned as `.stderr`. `compile_fail_permissive/` and
  `pass_permissive/` run without `strict-values`, `compile_fail_strict/` and
  `pass_strict/` with it, `compile_fail_datastar/` and `pass_datastar/` with `datastar`; the `js!` cases of
  `strict-values` are in `compile_fail_strict_datastar/` and `pass_permissive_datastar/`.
- **Render tests** (`locksley/tests/*.rs`): rendered output per rule. Files headed
  `// Derived from maud-0.28.0` are Maud's suite, edited mechanically only.
- **Round trip** (`syntax/tests/round_trip.rs`): the template bodies of the test
  suites, the corpus and the book parse and print back unchanged.
- **Formatter corpus** (`fmt/tests/corpus/`): hand-written inputs and their expected
  output, plus idempotence and rustfmt-cleanliness; `fmt/tests/rules.rs` pins single
  rules.
- **Generated tests** (`generated-tests/`, [0017](docs/decisions/0017-generated-tests.md)):
  properties on generated input, 256 cases each from a fixed seed. A hostile value in a value
  position gives the document of a harmless one, as html5ever parses it (`output`,
  `raw_text`); strings survive the JSON of `js!`, signals and `json(..)` (`json`,
  `raw_text`); generated templates print back, format cleanly and recover from errors
  (`round_trip`). `migrate` compiles the CLI's corpus `cli/tests/migrate/` as it is for Maud and as
  converted, and compares the documents.
- **Newest dependencies** (`just test-newest-deps`, monthly in CI,
  [0018](docs/decisions/0018-reserved-prefixes-in-the-tools.md)): the tests of the parser,
  formatter and CLI with updated dependencies, because `cargo install` ignores `Cargo.lock`
  and `proc-macro2`'s lexer changes in patch releases.
- **HTML names** (`just check-html-names`, monthly in CI, `cli/src/html/standards.rs`): the
  tables of `--strict-html` and the event handlers in `names` have every name that the indexes
  of the HTML Standard and SVG 2, and WAI-ARIA, list.
- **JS stubs** (`locksley/tests/js_stubs.rs`): the scan's rules and blind spots, and
  stubs of the JS files in `locksley/tests/js_actions/` called through `js!`.
- **Book** (`book-tests/`): the README and each chapter are doctests (the
  `strict-values` chapter with that feature); sync tests check that enforced
  rules quote their trybuild output, that the lints report the forms of the rules marked
  **lint**, and that the chapter "Lints" is the registry; `tests/js.rs` checks the `js` blocks against the
  JS files the `js_stubs!` doctests read (`book/src/static/js/actions/`).
- **Example apps** (`examples/*/src/tests.rs`): requests to the router; the import map against
  the pinned Datastar release. `cli/tests/examples.rs` runs `locksley check -D warnings` and
  `locksley fmt --check` in each app.
- `locksley` has a self dev-dependency with `axum`, `datastar` and `maud`, so
  its tests always build with them; the library without features is checked by clippy
  per feature and `cargo check --no-default-features`.
