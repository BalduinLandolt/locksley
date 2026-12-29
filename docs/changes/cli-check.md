# CLI: `locksley check`, lints, `list` and `--strict-html`

Status: part a done (2026-12-29); parts b, c and d answered

Issues: #3 (part a: compile-time checks and formatter changes), #4 (part b: `locksley
check` with lint levels), #5 (part c: `locksley list`, `--strict-html`), #6 (part d: the
book's lint reference and its sync tests), and #41 (canonical-form errors become lints),
which is done as part of b.

Decisions this plan builds on: [0001](../decisions/0001-design-baseline.md) (strict HTML
only in the CLI; agent friendliness), [0002](../decisions/0002-strictness-rule.md)
(strict about names, permissive about values),
[0010](../decisions/0010-formatter-whitespace-only.md) (the formatter never reorders).
Approved 2026-12-20 with the decisions in section 11, which revised Q2, Q3, Q8 and Q12
against the draft's recommendations. Revised 2026-12-28 with the decisions in section 12:
the canonical-form errors of the macro become lints.

The library rule: **strict about the syntax and names it can check, permissive about
values adopters need; projects opt into strictness through lint levels.** That makes the
lint system of this plan central: several checks decided with id families (0009) and the
value checks ([0011](../decisions/0011-value-checks.md)) are lints in this registry, not
compile errors.

## Summary

The command line tool beyond `fmt`:

- **`locksley check`** runs, without cargo, what the macros check (parse errors and
  `locksley_syntax::check`, with or without the Datastar rules) and adds **lints**:
  rules the compiler does not enforce, each with a snake_case name, a default level, a
  help and, where it is mechanical, a fix (`--fix`). Output as text (rustc-like) or
  JSON.
- **`locksley.toml`** (like `rustfmt.toml` and `clippy.toml`) sets `datastar = true` and
  the lint levels for a project; command line flags override it.
- **`locksley list`** prints the classes, ids, signals and Datastar attributes the
  templates use (and the ids and signals they declare), as text or JSON.
- **`locksley check --strict-html`** checks element and attribute names against pinned
  HTML, SVG 2 and ARIA tables.
- The book's **lint reference** and its "Coming from Maud" chapter are kept in step with
  the lint registry by tests; `llms.txt` is generated from the book.

`locksley migrate` is **not** part of this plan: it is its own step after this one and
after the framework features, best effort (Q8).

A survey of a real Datastar application's views (a few hundred templates) found that,
of the candidate lints collected so far, none fires at its default level. The one that
would fire (`data-show` without a hidden style) is an allow-level opt-in. Two candidates
become compile errors, two are dropped (moot since `js!`, or needing types), one is
split, and the rest are cheap syntax-only lints that guard against agent mistakes. That
is the expected shape: the lints are for the next view an agent writes.

Four sub-steps: **a** new compile-time checks and two formatter changes (syntax and fmt
crates), **b** `locksley check` with the registry, `locksley.toml`, the lints and
`--fix`, and the canonical-form errors moved from the macro into that registry (2.7),
**c** `locksley list` and `--strict-html`, **d** the book's lint reference and
the sync tests.

## 1. What exists

- `locksley-cli` (`cli/src/main.rs`, one file, about 300 lines): `locksley fmt [--check]
  [--max-width N] [PATH...]`, file collection (skips `target` and dot directories),
  atomic writes, exit status 0/1/2. `check`, `list` and `migrate` print "not
  implemented yet" and exit 2. Its tests (`cli/tests/fmt.rs`) run the binary through
  `CARGO_BIN_EXE_locksley`, so `just test` already builds it.
- `locksley-fmt` has `find_templates(source) -> Vec<Range<usize>>` (the brace bodies of
  `html!` and `html_lazy!`), but it is `#[doc(hidden)]`, "for tests", and only the
  corpus test uses it. There is no finder for standalone `js!`, and the CLI depends only
  on `locksley-fmt` and `tempfile`: no `syn`. Part b makes the finder a public API of
  `locksley-syntax` (`find`, moved from `fmt`, which then uses it) that also returns
  standalone `js!` bodies and `ids!` inputs, and gives the CLI `syn` (already in the
  tree through `locksley-syntax`; `full` feature) for the item lints. Files are parsed
  on a short-lived thread, as `fmt` does, because each `parse_str` grows `proc-macro2`'s
  thread-local source map (`syntax/src/lib.rs`).
- `locksley-syntax`: `parse_str` (tools mode: trivia, verbatim Rust text, spans with
  line, column and byte offsets), `check::check(&Template, &CheckOptions)` (all compile
  errors except rustc's), `datastar::{DATASTAR, lookup, split_name}`, `names`, `ids`
  (parses `ids!` input), `js` (the `js!` AST and `parse_tokens`). The AST walker
  (`walk`) is crate-private.
- `Diagnostic { span, end_span, message, help: Vec<String> }`: no machine-applicable
  suggestion yet. `check` builds a reordered element for the head-order help
  (`reordered_text`), but from abbreviated items (`=js!{ .. }`, shortened Rust, `{ .. }`
  for bodies): it is a help text, not source that a fix could write.

## 2. `locksley check`

### 2.1 Usage

```
locksley check [--config FILE] [--datastar | --no-datastar] [--strict-html]
               [--format text|json] [--fix]
               [-W LINT] [-A LINT] [-D LINT] [-D warnings] [PATH...]
```

- Paths as in `fmt` (files, directories, default `.`). Every `html!` and `html_lazy!`
  body is parsed and checked; standalone `js!` bodies outside templates are parsed with
  `js::parse_tokens` and checked in statement or value mode only where the mode is
  known (it is not, for a standalone value; those get the lints that need no mode). Rust
  items (structs deriving `Signals`, function bodies holding templates, `ids!` inputs)
  are parsed with `syn` or `locksley_syntax::ids` for the item lints (2.5).
- `--datastar` / `--no-datastar` override the config's `datastar` (2.2); either turns
  `CheckOptions::datastar` on or off, as the `datastar` feature does for the macro.
  Without both config and flag, `data-*` names are plain attributes, as in the macro
  without the feature.
- `-W`/`-A`/`-D LINT` set a lint's level (warn, allow, deny), as in rustc and clippy;
  `-D warnings` turns every warning into a denial. Flags override the config; later
  flags win.
- `--fix` applies the machine-applicable fixes (2.6) in place (atomic writes, as
  `fmt`), then prints what remains.

Exit status: **0** nothing at deny level; **1** a compile error (parse or `check`) or a
finding at deny level; **2** usage, configuration or I/O errors, or a file that does not
lex as Rust. This mirrors `fmt` (1 means "the code needs a change", 2 "the tool could
not do its job").

### 2.2 `locksley.toml`

A project's settings, in the shape of `rustfmt.toml` and `clippy.toml`:

```toml
# locksley.toml
datastar = true        # the app enables locksley's `datastar` feature
strict_html = false    # what --strict-html turns on

[lints]
polling = "deny"
data_show_without_hidden = "warn"
```

- Found like `rustfmt.toml`: the nearest `locksley.toml` from the current directory
  upwards; `--config FILE` names one explicitly. One file per run (no merging of nested
  files).
- Keys are snake_case. Unknown top-level keys and unknown lint names are errors (exit
  2), so a typo cannot silently turn a check off; a lint name that was renamed or
  removed names its successor in the message.
- `[lints]` values are `"allow"`, `"warn"` or `"deny"`. Precedence: the lint's default,
  then the config, then the command line, then a suppression comment for one site
  (2.4).
- `locksley fmt` reads the same file for one key, `max_width` (its `--max-width` flag
  overrides), so a project has one Locksley file.
- Detecting the `datastar` feature from `Cargo.toml` may come later; not in this plan.
- Parsed with the `toml` crate (licence and `cargo deny` checked in part b), into a
  struct with `deny_unknown_fields`.

### 2.3 Output

Text, one finding per block, in the shape agents already read from rustc:

```
warning[quoted_checkable_name]: `."panel"` skips the class check, and `panel` is a valid name
  --> src/pages/books.rs:40:17
   = help: write `.panel`
   = note: fixable with `locksley check --fix`
   = note: `quoted_checkable_name` is warn by default; set it in locksley.toml [lints]
```

Compile errors print as `error: ..` (no lint name; they are what `cargo check` would
say). A summary line ends the output (`2 warnings, 1 error`). `--format json` prints one
JSON object per line (JSON Lines), stable field names:

```json
{"file":"src/pages/books.rs","line":40,"column":17,"end_line":40,
 "end_column":24,"level":"warning","lint":"quoted_checkable_name","message":"..",
 "help":[".."],"fix":{"start":1234,"end":1241,"replacement":".panel"}}
```

(Shown wrapped; each object is one line. `lint` is `null` for compile errors; `fix` is
absent when there is none. `line` and `column` are 1-based, columns counted in `char`s
as `fmt`'s problems are (copy with non-ASCII letters is common; `proc-macro2` columns
are 0-based chars, the CLI adds one). `fix.start` and `fix.end` are byte offsets into
the file: the lint works on a template body and its spans are offsets into that body;
the CLI adds the body's offset in the file, once, where it turns a `Finding` into
output.) The CLI gets `serde_json` for this (licence and `cargo deny` checked in part
b).

### 2.4 Suppressing a finding

A comment on the line before the element (or the attribute) it concerns, with a
required reason:

```rust
html! {
    // locksley: allow(polling) the stock count of a supplier API that has no stream
    div data-on-interval__duration.60s=js!{ @get(Stock, signals = none) } {}
}
```

Comments are trivia in tools mode, so the CLI sees them and the macro ignores them; the
formatter keeps them in place. An `allow` without a reason, or naming an unknown lint,
is itself a warning (`suppression_without_reason`, `unknown_lint`). A comment before an
attribute makes the formatter wrap the head (comments in a head always do), so
suppressions sit before the element where possible.

The item lints see Rust through `syn`, which drops ordinary comments. They honour the
same comment by looking at the source lines directly above the item's span (the CLI has
the file text), so one form works everywhere. Standalone `js!` blocks and `ids!` entries
are suppressed the same way (comment on the line before).

### 2.5 Lints

Each lint: snake_case name, what it detects, what the detection needs, default level,
and whether `--fix` applies. "Syntax" means one template's AST in tools mode; "item
syntax" means the Rust file parsed with `syn` (or an `ids!` input); "types" means it
needs rustc, which the CLI does not have.

**This plan's lints:**

| Lint | Detects | Needs | Default | Fix |
|---|---|---|---|---|
| `quoted_checkable_name` | a quoted class, id or id-reference item whose text meets the naming rule and, unquoted, re-parses to the same name (`."panel"`, `# "books"`, `for=# "x"`, `js!{ # "x" }`; not `."x-2e"`, whose `2e` does not lex) | syntax | warn | yes |
| `quoted_datastar_name` | a quoted attribute name that, lowercased, is an exact known Datastar name: `datastar::lookup` finds it with a spec (`"data-on:click"`; `lookup` returns `Some` for every `data-` name, so the spec must be present). Runs only with `datastar`. Near misses are not reported: `did_you_mean` (distance up to 2) would flag `"data-test"` (one edit from `text`), a common custom attribute. Not reported where the quotes are the way out that a compile error's help names (a `__prop` outside the allowlist, a URL in `data-attr:`, a value the author trusts): the lint fires only when the unquoted attribute with the same value passes `check` | syntax, table | warn | when exact, lowercase and the value is `js!{..}`, `$name` or absent |
| `quoted_id_with_space` | a quoted id or id-reference item containing whitespace (`# "a b"` renders two ids and escapes the duplicate check) | syntax | warn | no |
| `constant_in_class_splice` | `.(..)`, `#(..)`, `class=(..)` or `id=(..)` whose expression is an `if` or `match` whose every branch is a `class::X` (or `id::X`) path | syntax | warn | no (help shows `.a[c].b[!c]`) |
| `class_alias` | a class or id splice of a local bound in the same function to `class::X`/`id::X` (`let`, or a tuple from `match` arms); a class passed in as a parameter (`table.tbl.(kind)`) is the normal component pattern and is not reported | item syntax | allow | no |
| `constant_id_new` | `Id::new("literal")` in an id position, id-reference value or `js!` `#(..)`; must not report the same site as `id_from_string` | syntax | warn | no (help: declare it in `ids!`) |
| `id_from_loop_index` | an id splice inside `@for (idx, ..) in <iter>` where the iterator chain contains `.enumerate()` (any adapters after it) and the pattern is a tuple: its first element's binding, whatever its name, appearing as an identifier token (not a substring) in the splice; an inner loop that rebinds the name shadows it | syntax (heuristic: an alias through `@let` or a helper's own variable hides it) | warn | no |
| `polling` | `data-on-interval*` whose `js!` calls `@get` (a spliced `(value)` is not looked into) | syntax, `js!` AST | warn | no |
| `client_routing` | `href="#"` together with a `data-on:click` on the same element; reads the attribute the way the value checks' URL rules do | syntax | warn | no |
| `spaced_dot_in_name` | **only without `datastar`**: a `.` inside a `data-` attribute name with whitespace before it (`data-ignore__self .card`): with the feature off it is silently part of the name. With `datastar` it is not linted: the misplaced class on a modifier is already a compile error, and on a signal key (`data-indicator:busy .card` is the signal `busy.card`) or after `__event` it is valid. The formatter keeps the space (4.1), so the evidence survives formatting | syntax with trivia (tools mode only) | warn | no (two readings; help shows both) |
| `local_signal_deserialized` | a struct deriving `Signals` and `Deserialize` (also `serde::Deserialize`, a second `#[derive]`, or `cfg_attr(.., derive(Deserialize))`) with a field starting with `_` that is not `#[serde(skip)]` or `skip_deserializing` (the server never receives a local signal). A hand-written `impl Deserialize` is out of reach | item syntax | warn | no |
| `data_show_without_hidden` | an element with `data-show` and no `style` attribute (any value: `style="display:none"`, `style=[hidden()]`); opt-in for projects whose views always start hidden | syntax | **allow** | no |
| `unknown_element_or_attribute` | `--strict-html` (section 6) | syntax, tables | deny when `strict_html` is on, else off | no |
| `unknown_lint` | a suppression comment naming no lint | comment | warn | no |
| `suppression_without_reason` | `// locksley: allow(x)` with nothing after it | comment | warn | no |

**Lints decided with id families and the value checks** (their detection rules are in
[0009](../decisions/0009-id-families.md) and [0011](../decisions/0011-value-checks.md), the
names and levels here). This plan provides the registry, the config, the levels and the
output; each of these is implemented in whichever lands later, part b or the owning
change, and listed in the registry from then on.

| Lint | From | Detects | Default |
|---|---|---|---|
| `id_from_string` | id families | a string in `#(expr)` or the `#{..}` block form instead of an `Id` or a family | warn |
| `id_family_overlap` | id families | two families in one `ids!` that can render the same id | warn |
| `url_from_string` | value checks | a non-literal, non-route value in `href`, `src`, `action`, `formaction`, `xlink:href` | warn |
| `inline_handler` | value checks | a literal event handler attribute value (`onclick="..."`) | warn |
| `script_style_splice` (working name) | [0015](../decisions/0015-raw-text.md) | what compiles inside `script` and `style` and is probably a mistake: the list in the book, `reference/syntax.md`, "What the compiler does not catch", with the additions in the comments of #4 (a backtick next to `(json(..))`) | warn |

**Canonical-form lints** (2.7): compile errors of the macro before this plan, lints from
part b on; deny by default.

| Lint | Detects | Needs | Default | Fix |
|---|---|---|---|---|
| `constant_splice` | a splice whose whole expression is a constant path where the literal exists: `.(class::X)`, `#(id::X)`, `for=(id::X)`, a list item `#(id::X)`, and the named spellings `id=(id::X)` and `class=(class::X)` | syntax | deny | yes (`.x`, `#x`) |
| `family_splice` | a splice of a family call or of `id!`: `#(id::book__(x))`, `#(id!{book-(x)})` | syntax | deny | yes (`#book-(x)`) |
| `id_list_of_one` | an id list with one item: `attr=(#a)`, `attr=(#(x))` | syntax | deny | yes (`attr=#a`, `attr=(x)`) |
| `spliced_id_reference` | a single spliced item as an id-reference value: `attr=#(x)` | syntax | deny | yes (`attr=(x)`) |

`id_from_string` and `url_from_string` are about the *type* of a spliced value, which
the CLI cannot see. They stay syntax approximations at warn level (a string literal,
`format!`, `.to_string()`, a `&str` parameter in the same function); anything the CLI
cannot classify is not reported. An application that wants exact checks enables
`strict-values` (0002), which turns those values into compile errors.

Where the code lives: the template lints in a new module `locksley_syntax::lint` (they
reuse the crate-private walker, `names` and `DATASTAR`; one entry point
`lint(&Template, &LintOptions) -> Vec<Finding>`, a `Finding` being a `Diagnostic` with a
lint name and an optional fix); the item lints (`class_alias`,
`local_signal_deserialized`, `id_family_overlap`) and strict HTML in `locksley-cli`,
which gets `syn` for them (section 1). The lint registry (name, default level, one-line
summary, a wrong and a right example, the owning change) is one table in `lint`, so
`--help`, the config's validation and the book's sync test read the same list.
ARCHITECTURE.md gets the invariant: lints live in `lint` (or the CLI for item lints),
never in `check` (a lint has a level a project chooses; a `check` rule is a compile
error), and a new strictness about values is a lint first.

### 2.6 `--fix`

`Diagnostic` gets an optional `fix: Option<Fix>` (`Fix { range: Range<usize>,
replacement: String }`, byte offsets into the parsed body), filled where the change is
unambiguous:

- **Element head order** ([0005](../decisions/0005-head-order.md)). Head reordering
  lives here; the formatter never reorders (Q5). Offered exactly where `check` offers a
  reordered element (not with two ids, not with several ids after `attr=#x`), and not
  for `aria-labelledby=#a #b` (the likely intent is the list `(#a #b)`, which changes
  what renders; the help shows it). `reordered_text` cannot be reused (it abbreviates,
  section 1): a new function moves source byte ranges, each item with its own source
  text. Trivia: a comment between items moves with the item after it; the whitespace in
  front of each moved item is dropped and the formatter (below) lays the head out again.
  Codegen renders classes, the id, then named attributes whatever the source order
  (`macros/src/generate.rs`), so the fix never changes the output.
- `quoted_checkable_name`: drop the quotes (and the space after `#` where it was only
  needed for the quote). The checked name then needs `class::PANEL` or `id::BOOKS`,
  which the CLI cannot see (the class module is in `OUT_DIR`): if it is missing, the fix
  surfaces a rustc error. That is by design (the quote was hiding it); the output says
  so.
- `quoted_datastar_name`: unquote the name, only when it is exact and lowercase and its
  value is `js!{..}`, `$name` or absent. A string value (`"data-on:click"="save()"`)
  would become a compile error, and a spliced `(expr)` may not implement the attribute's
  value trait, so those get the help only.

- The canonical-form lints (2.7): each replaces the span of one splice or one value
  with the literal form, the text the macro's help prints for these errors (it is not
  abbreviated, unlike the reordered element). A constant or family whose name does not
  decode to a literal gets the help only.

After fixing, the CLI formats each changed template with `locksley-fmt` (the reordered
head may change the layout), so `check --fix` leaves the file `fmt --check` clean. What
the CLI can prove about a fixed template: it re-parses, tools-mode `check` reports
nothing new, and for the head-order fix the macro's expansion text is identical. It
cannot prove that rustc accepts it (name fixes depend on the app's modules). Fixes never
overlap within one run (one fix per element head; overlapping ones wait for the next
run, and the output says so).

### 2.7 Canonical-form errors become lints (#41)

About half of `syntax/src/check.rs` serves ids, and the largest share of that rejects
templates that render correctly but use a spelling other than the preferred one. Those
are style rules, and 0002 says a new strictness is a lint first. Decided (Q15 to Q19):

- **Moved**: the four lints of the table in 2.5. `cargo build` alone no longer enforces
  the canonical spelling; `locksley check` does (Q15).
- **Deny by default** (Q16), so a project that runs `locksley check` at all keeps the
  strictness it had, without configuration, and can lower a level in `[lints]`.
- **Stay compile errors** (Q18): a name twice in one id list (more likely a mistake than
  a style, and it needs none of the expression matching), and the forgotten bracket
  (`aria-labelledby=#a #b`): the ordering error of 0005 stays, without the rebuilt list
  in its help. Unchanged: the naming rule, head order, id references on other
  attributes, strings on id-reference attributes (0004), a list on a single-id
  attribute, and what rustc reports through the constants.
- **Leaves the macro path**: `id_literal`, `family_call`, `family_macro`,
  `constant_path`, `constant_splice` and the text helpers that print a repaired template
  (`family_text`, `hole_text`, `list_id_text`, `forgotten_list`, parts of `attr_text`).
  The matching moves to `lint`, where it also builds the fix. `names::segments_of_fn`
  stays if the lint reads a family's function name back into its shape.
- **Tests and docs**: the trybuild cases that pin these messages
  (`splice-of-constant`, `id-family-splice-of-call`, `id-list-single-item`,
  `id-list-single-splice`, `id-list-splice-of-constant`) become cases in
  `syntax/tests/lint.rs`; the book's rows for them change from **enforced** to **lint**;
  the final commit revises 0003, 0004 and 0009.
- **Net effect**: the macro's `check` and its compile-fail suite shrink; the matching
  code is not deleted but moved, so the workspace total may not shrink. Part b records
  the numbers (lines of `check.rs`, compile-fail cases, lines of `lint`) before and after
  in the decision log.

Between part a and part b nothing changes for adopters: the errors stay in the macro
until the commit that adds the lints removes them (Q17).

## 3. The candidate lints

Verdict per candidate collected so far (the canonical-form lints of 2.7 are not
candidates: they were compile errors): **keep** (a lint in 2.5), **compile error** (a
`check` rule in part a), **moot** (enforced by rustc or the macro since `js!`, or by the
head order), **drop**.

| # | Candidate | Verdict | Detection |
|---|---|---|---|
| 1 | Quoted name that passes the naming rule | keep: `quoted_checkable_name` | syntax |
| 2 | Quoted Datastar name | keep: `quoted_datastar_name`, exact names only (near misses would flag custom attributes such as `"data-test"`) | syntax, table |
| 3 | Dash plugin written with a colon (`data-on:interval`, `intersect`, `signal-patch`) | **compile error** with `datastar` (Q1); the plugin list comes from the table (every `data-on-X` plugin makes `data-on:X` an error), so it follows a Datastar bump. An app dispatching a custom event named `interval` uses the quoted escape hatch | syntax, table |
| 4 | Indirect constant splices | split: `constant_in_class_splice` (warn), `class_alias` (allow), and `id=(id::X)` / `class=(class::X)` join the lint `constant_splice` (deny; Q19, revised from a compile error) | syntax; the alias needs the function's syntax |
| 5 | Constant `Id::new` in a template | keep: `constant_id_new` (`id_from_string` must not report the same site) | syntax |
| 6 | Ids from loop indexes | keep: `id_from_loop_index`, heuristic | syntax |
| 7 | `data-show` without an initial hidden style | keep as **allow** (opt-in): `data_show_without_hidden` (Q12). Whether the first render hides it is runtime state the CLI cannot see; elements visible on first render (a dialog patched in already open) are legitimate | syntax (cannot be decided in general) |
| 8 | `data-nonce` off `<html>` | **compile error** with `datastar` (Q1; Datastar reads only `documentElement`, so there is no valid other place) | syntax |
| 9 | Polling (`data-on-interval` with `@get`) | keep: `polling`, warn; legitimate polls carry a suppression comment with the reason | syntax, `js!` AST |
| 10 | Signal count | **drop** (Q12). Per page it needs types (which signal structs a page renders); per struct any threshold is arbitrary. Every signal is a typed field and an unused one is `dead_code` | types |
| 11 | Long expressions | **drop (moot since `js!`)** (Q12). `js!` has no arithmetic, loops, functions or globals; measured `js!` blocks are short (median under 30 characters, none over 120) | syntax |
| 12 | Local signals deserialised | keep: `local_signal_deserialized` (the derive cannot see `Deserialize`, so it cannot be a compile error) | item syntax |
| 13 | Client routing (`href="#"` plus `data-on:click`) | keep: `client_routing`. The `pushState` half is **moot since `js!`** (globals are reserved) | syntax |
| 14 | A class glued to a Datastar name when `datastar` is off (`data-ignore__self .card`) | keep: `spaced_dot_in_name` (without `datastar` only); the formatter keeps the space (4.1) | syntax |
| 15 | Quoted id with whitespace | keep: `quoted_id_with_space` | syntax |
| 16 | An `__event` tag, or a signal path's last segment, that is a class of the `class` module | **drop** (Q12): needs the app's class list (types); without `datastar`, `spaced_dot_in_name` catches the usual spelling; with it, both forms are valid | n/a |
| 17 | An element id right after an id-reference value | **moot** (the head order makes it an ordering error) | |
| 18 | A `data-on` key that is not a DOM event (generalises 3) | **drop** (Q12): custom events (dispatched by the app's JS, such as a `longpress`) are legitimate, so the list could never be closed | |

## 4. Compile-time checks and formatter changes (part a)

### 4.1 Formatter: a spaced `.` in a `data-` name keeps its space

Today `div data-indicator:busy .card {}` formats to `div data-indicator:busy.card {}`:
the formatter removes the space, which was the only sign that `.card` was meant as a
class. Decided (Q6): **the formatter keeps the author's space** before such a `.`
(printed as exactly one space; a line break becomes a space). The output stays a fixed
point, and `spaced_dot_in_name` (without `datastar`) reports it. With `datastar`,
`data-indicator:busy .card` is a valid signal path and keeps its odd space until the
author removes it; the formatter is feature-agnostic and does not decide which reading
is meant. The policy in the book's "Formatting" chapter ("Names print glued as
written") gets the exception.

### 4.2 Formatter: the last multi-line attribute value overflows

An author's line break inside an attribute value (a splice that spans lines, or a
string literal with a newline) makes the value a multi-line fragment, and a head with a
multi-line fragment always wraps. Today:

```rust
// before
div.card title="x" data-show=(cond(
    a, b)) { "x" }
// after locksley fmt today
div.card
    title="x"
    data-show=(cond(
        a, b))
{
    "x"
}
```

Decided (Q7), rustfmt's "overflow the last argument": when the **last** attribute's
value is a multi-line Rust fragment or literal (a splice or a string, not `js!`) and is
the only one, the head up to its first line fits, and its last line fits with what follows
it there (the ` {` of a body, ` {}` or `;`), the head stays on one line and
the fragment continues verbatim (its continuation lines reindented as today); a body
then follows the fragment's last line (`a, b)) { "x" }`). Any other multi-line fragment
still wraps the head. Expanded `js!` values keep today's rule (a `js!` that expands
wraps the head, also for a single attribute); extending the rule to them is a separate
idea. The corpus gets one new case each way.

### 4.3 New `check` rules (compile errors)

With `CheckOptions::datastar` (Q1):

- `data-on:X` where `data-on-X` is a plugin in the table: "`data-on:interval` listens
  to a DOM event named `interval`, which never fires; Datastar's interval is the plugin
  `data-on-interval`" with help `data-on-interval__duration.1s=..`. Trybuild case
  `compile_fail_datastar/datastar-dash-plugin.rs`.
- `data-nonce` on an element other than `html`: "Datastar reads `data-nonce` only from
  `<html>`". Trybuild case `compile_fail_datastar/datastar-nonce-element.rs`.

`id=(id::X)` and `class=(class::X)` are not part of this step (Q19): they render
correctly, so they are canonical-form lints (`constant_splice`, 2.7) in part b.

These fit the library rule: they are about names Locksley can check, with no valid use
of the wrong form. The book's "Coming from Maud" rows move from "convention" to
"enforced" with the case name; book examples that compile `data-on:interval` or
`data-on:intersect` as convention forms move to the trybuild case, and the sentence
"Locksley does not check `data-on` keys against event names" gets "except the dash
plugins' names".

## 5. `locksley list` (part c)

```
locksley list [classes] [ids] [signals] [datastar] [--json] [--config FILE]
              [--datastar | --no-datastar] [PATH...]
```

Without a kind it lists all four (Q9). Text, one name per line with its count and first
location; `--json` one object per name (JSON Lines):

```json
{"kind":"id","name":"page-title","declared":"src/ids.rs:12",
 "uses":[{"file":"..","line":40,"column":17}]}
```

- **classes**: literal classes used in templates (`.book-list`), with their uses. The
  declarations are the app's generated `class` module, which the CLI cannot see (it
  lives in `OUT_DIR`); `declared` is absent.
- **ids**: declarations from every `ids!` invocation (`locksley_syntax::ids`; families
  with their key types), uses in templates and `js!` (`#name`).
- **signals**: fields of structs deriving `Signals` (not `patch`), with the kind read
  from the field type's last path segment by the runtime's own table (`SignalType` is
  sealed: `bool` is `Bool`; `i8`, `i16`, `i32`, `i64`, `u8`, `u16`, `u32`, `f64` are
  `Num`; `String`, `&str`, `Cow<str>` are `Str`); an alias or any other path prints
  `unknown`. The table is copied into the CLI with a test against `locksley/src/js.rs`
  (the runtime crate is not a dependency of the CLI). Plus `server` and local (`_`)
  marks and the `$name` uses.
- **datastar**: the Datastar attributes used, by plugin, with keys and modifiers.

What it is for: an agent asking "which ids exist, which signals can I read, what kind is
`$cart_total`" gets the answer in one call instead of grepping four modules. Unused
declarations are not listed specially: rustc's `dead_code` already reports them.

## 6. `--strict-html` (part c)

`locksley check --strict-html` (or `strict_html = true` in `locksley.toml`) turns on one
lint, `unknown_element_or_attribute` (deny while on; a project can lower it in
`[lints]`):

- Elements: the HTML elements (WHATWG, pinned date) plus custom elements (a hyphen in
  the name). Attributes: global attributes, the element's own, `data-*` (checked by the
  Datastar rules when `datastar` is on), `aria-*` against WAI-ARIA 1.2 states and
  properties. Event handler attributes are the value checks' (`inline_handler`). Quoted
  names stay the escape hatch.
- **SVG** (Q10). Apps inline icons (`svg` with `path`, `circle`, `rect` and attributes
  such as `viewBox`, `d`, `cx`, `stroke-width`). Inside `<svg>` the SVG 2 element and
  attribute tables apply (`viewBox` keeps its case); an `svg` element's own attributes
  are SVG attributes. MathML (`<math>` and its subtree) is skipped.
- Tables: from the `wooorm` packages (`html-element-attributes`, `html-tag-names`,
  `svg-tag-names`, `svg-element-attributes`, `aria-attributes`; MIT). They ship ES
  modules, not JSON, so part c converts them once into Rust tables in the CLI (the
  conversion recorded in the decision log, no Node at build time), with version and
  source in a header comment and the attribution in `NOTICE` (`cargo deny` sees crates,
  not vendored data). A test checks a few known entries; a bump is a deliberate edit,
  like a Datastar bump.

## 7. The book's lint reference (part d)

### 7.1 Content

- A third mark beside **enforced** and **convention** in the book's rule lists
  ("Coming from Maud", "Datastar with Locksley"): **lint** ("`locksley check` reports
  it: `polling`, warn by default").
- A reference section "Lints" (in the chapter on the CLI, or its own chapter; decided in
  part d): the registry of 2.5 (this plan's lints and those of the value checks and id
  families that exist by then), each with its wrong and right form, how to set levels in
  `locksley.toml`, how to suppress one site, and what was dropped and why (one line
  each).
- `llms.txt` is generated from the book by `mdbook-llms`; its preamble names the CLI and
  links "Coming from Maud" and the lint reference. AGENTS.md links the chapters and
  duplicates nothing.

### 7.2 Sync tests

- The lint section of the book equals what the registry prints (`lint::REGISTRY`), so
  adding a lint without updating the book fails; `LOCKSLEY_BLESS=1` rewrites that
  section, as the fixture snapshots do. The test lives where it can read both: in
  `book-tests` with a dev-dependency on `locksley-syntax` (the runtime crate must not
  depend on it).
- Each lint-marked rule in the book names a lint in the registry, and the test runs the
  lint on the rule's wrong form (fires) and right form (does not fire).
- The sample `locksley.toml` in the book parses with the CLI's config parser.
- The rows of 4.3 move to **enforced** with their trybuild cases; the rows of the
  canonical-form lints (2.7) move from **enforced** to **lint**.

## 8. Adopters

What an app does to use this:

- A `locksley.toml` at the repository root:

  ```toml
  datastar = true
  strict_html = false   # true once --strict-html reports nothing

  [lints]
  # Defaults otherwise; `-D warnings` in CI makes every warn-level lint fail.
  class_alias = "allow"
  data_show_without_hidden = "allow"
  ```

- A recipe that runs template formatting and the lints after the tests, in the app's
  `check-all` and CI:

  ```make
  locksley:
      cargo build -q --workspace --bin locksley
      target/debug/locksley fmt --check src
      target/debug/locksley check -D warnings src
  ```

  Building with `--workspace --bin locksley` (rather than `cargo run -p locksley-cli`)
  reuses the binary the workspace's test build made, where the CLI is a workspace
  member or a git dependency built with the same features; part b confirms with
  `cargo build -v` that nothing is rebuilt. Both commands take well under two seconds
  on a few hundred templates.
- An app's own test that rejects every quoted `data-*` name is stricter than
  `quoted_datastar_name` (any `data-*`, any case, any string literal) and may stay.
- `locksley fmt` and `check` are never run over Locksley's own formatter corpus or the
  ported Maud tests, which hold invalid or unformatted templates on purpose.

## 9. Sub-steps

### a: compile-time checks and formatter changes (done, 2026-12-29)

`check` rules of 4.3, formatter changes of 4.1 and 4.2. Done when: trybuild cases cover
the new errors; `fmt/tests/rules.rs` covers the kept space before a `.` in a `data-`
name and the last-value overflow both ways; the corpus is unchanged (or its diff is
reviewed and explained); `just check-all` passes.

### b: `locksley check`

`Fix` on `Diagnostic`, `locksley_syntax::lint` with the registry and the template lints,
the canonical-form lints with their fixes and the removal of their `check` rules (2.7,
closes #41), the item lints in the CLI, `locksley.toml` (and `max_width` for `fmt`),
suppression
comments, text and JSON output, `--fix` (head order and the quoted names), exit
statuses, the public template finder (with standalone `js!` and `ids!`), and the lints
of the value checks and id families whose owning change has landed by then. Done when:
`syntax/tests/lint.rs` has a firing and a non-firing case per lint and per suppression
rule; `cli/tests/check.rs` covers output formats (columns with non-ASCII text), config
discovery and precedence (default, file, flags, suppression), unknown keys and lint
names, levels, exit statuses and `--fix` (the fixed file is `fmt --check` clean,
re-parses, tools-mode `check` reports nothing new, and for head order the expansion
text is identical); the canonical-form spellings compile under `html!` and are denied
by `locksley check` with a fix that yields the literal form; `locksley check -D warnings`
passes on an existing app's views with
its `locksley.toml`, or each finding is explained.

### c: `locksley list` and `--strict-html`

Done when: `cli/tests/list.rs` pins the text and JSON output on a fixture crate
directory; strict HTML has firing and non-firing cases for elements, attributes, custom
elements, `aria-*`, SVG, MathML (skipped) and quoted names; it reports nothing on an
existing app's views (or each finding is explained); the tables' attribution is in
`NOTICE`.

### d: the book's lint reference

Done when: 7.1 is written and the sync tests of 7.2 pass.

Order: part a is independent (it adds no canonical-form error, so it does not grow the
code that part b moves). Part b provides the registry the id-family and value-check
lints join; whichever of part b and the owning change lands later implements them. Part
c's strict HTML leaves event handler attributes to the value checks
(`inline_handler`). `locksley migrate` is a later step, after this plan and the
framework features.

## 10. Risks

- **R1. Lints nobody runs.** Mitigated by the adopters' recipe with `-D warnings` in CI
  and by the agent-facing docs (AGENTS.md, `llms.txt`, the book) naming it.
- **R2. False positives teach agents to suppress.** Every lint at warn or deny fires 0
  times on the surveyed app (the canonical-form lints cannot fire on code that compiled
  before part b); the noisy one (`data_show_without_hidden`) is allow by
  default. Suppressions need a reason, and a lint that turns out noisy goes to `allow`
  with the reason recorded in the decision log.
- **R3. Two places for one rule.** A rule is either a compile error (`check`) or a lint
  (`lint`), never both; the registry and the book's marks make that visible.
- **R4. `datastar` out of step with the app's feature.** A wrong setting gives false
  errors (or misses them). `locksley.toml` states it once per project; detecting the
  feature from `Cargo.toml` may come later.
- **R5. Fix mode changes code agents did not ask to change.** Fixes are only the
  unambiguous ones listed in 2.6; `--fix` is opt-in and never runs in CI.
- **R6. Vendored HTML tables age.** Pinned like Datastar; a bump is deliberate.
- **R7. Type-level lints from the CLI are approximations** (`id_from_string`,
  `url_from_string`, 2.5). A miss is silent; a false positive is suppressible. Exact
  checks come from `strict-values`.
- **R8. Config typos.** Unknown keys and lint names are errors, so a misspelt
  `[lints]` entry cannot silently leave a lint at its default.

## 11. Decisions (user, 2026-12-20)

- **Q1. Compile errors** under `datastar` for `data-on:interval`, `data-on:intersect`,
  `data-on:signal-patch` and `data-nonce` off `<html>` (4.3). As recommended.
- **Q2. `locksley.toml`** (revised from the draft's `--datastar` flag): `datastar = true`
  and a `[lints]` table of levels, like `rustfmt.toml` and `clippy.toml`; command line
  flags override it (2.2). Detecting the feature from `Cargo.toml` may come later.
- **Q3. snake_case lint names** (revised from kebab-case): `id_from_string`, with
  clippy's flags `-W`, `-A`, `-D` (2.1, 2.5).
- **Q4. Suppression comment with a required reason**: `// locksley: allow(polling)
  reason` (2.4). As recommended.
- **Q5. Head reordering in `check --fix`**; the formatter never reorders (2.6). As
  recommended.
- **Q6. The formatter keeps the author's space** in `data-x .class`, and a lint
  (`spaced_dot_in_name`) reports it (4.1). As recommended.
- **Q7. Overflow the last multi-line attribute value**, rustfmt style (4.2). As
  recommended.
- **Q8. `locksley migrate` is built, but not in this plan** (revised): its own step
  after this one and after the framework features; best effort (syntax and constant
  splices converted, the rest marked with `TODO` comments), not byte-identical.
- **Q9. `list` covers classes, ids, signals and Datastar attributes**, text and JSON
  (section 5). As recommended.
- **Q10. SVG 2 tables inside `<svg>`** under `--strict-html`; MathML skipped (section 6).
  As recommended.
- **Q11. Template formatting and `check -D warnings` in the adopter's CI** through one
  recipe reading `locksley.toml` (section 8). As recommended.
- **Q12. Dropped**: signal count, long `js!`, the class-list checks and DOM event
  names. **Kept** (revised): `data_show_without_hidden` as an allow-level opt-in lint
  (2.5).
- **Q13. From the id-family and value-check answers**: the lints `id_from_string`,
  `id_family_overlap`, `url_from_string`, `inline_handler`, `quoted_datastar_name`
  (exact known names) and `script_style_splice` join the registry at warn unless stated
  (2.5).
- **Q14. Type-level lints stay approximations** (decided after the revision,
  2026-12-20, for R7): `id_from_string` and `url_from_string` are syntax approximations
  at warn level; an application that wants exact checks enables `strict-values` (0009
  for ids, the value checks for URLs).

## 12. Revisions (user, 2026-12-21 to 2026-12-29)

From the complexity sweep (#48) and the discussion of #41.

- **Q15. The weaker guarantee is accepted**: the canonical spellings are enforced by
  `locksley check`, no longer by `cargo build` alone (2.7).
- **Q16. The moved lints are deny by default**: what was an error stays an error for a
  project that runs `locksley check` (2.5, 2.7).
- **Q17. #41 is done together with part b**, not before, so there is no stretch without
  enforcement and the registry starts with lints that real templates have triggered.
- **Q18. Two errors stay in the macro**: a name twice in one id list, and the forgotten
  bracket (`aria-labelledby=#a #b`) without the rebuilt list in its help (2.7).
- **Q19. Part a loses `id=(id::X)` and `class=(class::X)`** as compile errors (revises
  candidate 4 and section 4.3); they are part of `constant_splice`.
- **Q20. "Compiles but probably wrong" in `script` and `style` is a lint**, not more
  compile errors; the compile error stays for the plain string (0015, 2.5).
- **Q21. The scope of the CLI in 0.1 stays** (2026-12-21): `list` and `--strict-html`
  (part c) are not moved out.
- **Q22. `quoted_datastar_name` is not reported where the unquoted form is a compile
  error** (2026-12-29): otherwise the lint contradicts the helps that say "quote the
  name" (2.5).
- **Q23. The names of the canonical-form lints** (2026-12-29): `constant_splice`,
  `family_splice`, `id_list_of_one`, `spliced_id_reference` (2.5).

- **Q24. The heuristic lints** (`class_alias`, `id_from_loop_index`, `id_from_string`,
  `url_from_string`) are built in part b right away, not on evidence (2026-12-29).
- **Q25. The head-order `--fix` is built in part b as planned** (2.6); `locksley migrate`
  reuses it (2026-12-29).

Formatter change 4.1, which the sweep questioned, was implemented in part a as planned.

## Decision log

Decisions made during implementation, one line each with the reason. **(visible)** marks
what a template author sees.

### Part a (#3)

Status: done; the user accepted the log on 2026-12-29, with a veto on entry 12.

The two compile errors (4.3):

1. **(visible)** The help for `data-on:interval` keeps the modifiers as written and adds
   none: `data-on:interval__duration.1s` gives `data-on-interval__duration.1s=js!{ .. }`,
   `data-on:interval` gives `data-on-interval=js!{ .. }` (one second is Datastar's
   default). A fixed example duration would be a second place that knows modifier names.
   Modifiers the plugin does not have are dropped.
2. **(visible)** A second help names the way out for an app's own event of that name: the
   quoted attribute name (candidate 3).
3. **(visible)** `data-on:signal-patch-filter` is an error too: it follows from "every
   `data-on-X` plugin in the table". Datastar has no plugin of that name, only an attribute
   that `on-signal-patch` reads, so the message says "is the attribute `data-on-..`" for all
   four, not "is the plugin" as in 4.3.
4. **(visible)** `data-on-signal-patch:filter` stays valid, although
   `data-on-signal-patch-filter` is a plugin: the rule is for event keys, and the bundle
   accepts that key.
5. **(visible)** With a `__case` that changes the event name
   (`data-on:signal-patch__case.camel` listens to `signalPatch`) there is no error: an app
   can dispatch that event.
6. **(visible)** Upper case, quoted parts and a double colon (`data-on:Interval`,
   `data-on:"interval"`, `data-on::interval`) get this error directly, not first the one
   about the spelling, whose help would lead to it. `data-onn:interval` gets no suggestion.
7. **(visible)** `data-nonce` on an element without a name is an error (it is a `div`);
   the quoted `"data-nonce"` is not checked, as every quoted name. `body data-NONCE=(n)` and
   `body data-"nonce"=(n)` get the spelling error first and this one after it is fixed
   (accepted review nit).
8. No new column in the Datastar table: the rule for the nonce follows from the value kind
   `Nonce`, which only `data-nonce` has.

The space before a `.` (4.1):

9. **(visible)** Any whitespace before the `.` counts, also in `__debounce . 300ms`, which
   becomes `__debounce .300ms`: the formatter does not guess what is a class. The corpus
   case `datastar.rs` changes in two lines for this reason.

The overflow (4.2):

10. **(visible)** Only `name=(expr)`, `name="text"` and their `name?=` forms overflow. A
    toggler or option (`title=[..]`), an id reference (`for=#(..)`), a class or id splice
    and a `{ .. }` value wrap as before: 4.2 names a splice or a string as the value.
11. **(visible)** A comment between template tokens of the head, or before the body, wraps
    the head as before.
12. **(visible)** The value's last line, with the ` {`, ` {}` or `;` after it (and the comma
    of a `@match` arm), has to fit too, else the head wraps. A line in the middle of the
    value is verbatim and does not count. (The first version measured only the first line,
    so the ` {` could pass the width: vetoed by the user, 2026-12-29; 4.2 states the rule.)
13. The corpus case `multiline.rs` changes for its existing multi-line attribute, which
    overflows now, and has two new functions, one each way.

Not done, and left to part d as planned: the mark **lint** in the book. `spaced_dot_in_name`
does not exist yet, so the "Formatting" chapter gives the reason for the kept space without
naming a lint.
