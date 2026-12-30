# CLI: `locksley check`, lints, `list` and `--strict-html`

Status: part a done (2026-12-29); part b done (2026-12-30), decisions in
[0021](../decisions/0021-cli-check.md); part c cleanup; part d done
(2026-12-30, section 15), decisions in 0021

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
| `polling` | `data-on-interval*` whose `js!` calls `@get` or `@query` (a spliced `(value)` is not looked into) | syntax, `js!` AST | warn | no |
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
| 9 | Polling (`data-on-interval` with `@get` or `@query`) | keep: `polling`, warn; legitimate polls carry a suppression comment with the reason | syntax, `js!` AST |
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
locksley list [classes] [ids] [signals] [datastar] [--format text|json] [--config FILE]
              [--datastar | --no-datastar] [PATH...]
```

Kinds come before the paths (`./ids` is a path); without a kind it lists all four (Q9).
`--config`, `--datastar` and `--no-datastar` mean what they mean for `check`. Without
`datastar` there are no signals and Datastar attributes: no kind means classes and ids, and
asking for `signals` or `datastar` is an error (exit 2) that names the setting (Q38).

Text, one name per line, sorted by kind and name, with its uses and the place of its first
declaration, or of its first use:

```
class     book-list            3 uses  src/views.rs:40:17
id        book-(i64)           1 use   declared src/ids.rs:14:5
id        page-title           2 uses  declared src/ids.rs:12:5
signal    $cart_total: Num     4 uses  declared src/signals.rs:8:5
signal    $_open: Bool, local  1 use   declared src/signals.rs:9:5
datastar  data-on:click        2 uses  src/views.rs:41:9

Not counted are, for example, uses in Rust code (`id::X`, `id!{ .. }`), in `macro_rules!`, in
strings and in the values of `class=..` and `id=..`. A name with 0 uses can be in use.
```

`--format json` prints one object per name (JSON Lines), with every place:

```json
{"kind":"id","name":"page-title",
 "declared":[{"file":"src/ids.rs","line":12,"column":5}],
 "uses":[{"file":"src/views.rs","line":40,"column":17}],"uses_complete":false}
```

- **classes**: literal classes used in templates (`.book-list`, `."md:flex"`, and with
  `datastar` the key of `data-class:active`), with their uses. The declarations are the app's generated `class` module, which the CLI cannot see (it
  lives in `OUT_DIR`); `declared` is absent.
- **ids**: declarations from every `ids!` invocation (`locksley_syntax::ids`; families
  with their key types), uses in templates and `js!` (`#name`, `#book-(x)`, `for=#name`). A
  use belongs to each declaration of its shape: the syntax does not show which `id` module
  is in scope. An undeclared family prints as `book-(..)`.
- **signals**: fields of structs deriving `Signals` (not `patch`), each declaration with its
  struct, the field's type as written, and the kind read from the type's last path segment by
  the runtime's own table (`SignalType` is sealed: `bool` is `Bool`; `i8`, `i16`, `i32`,
  `i64`, `u8`, `u16`, `u32`, `f64` are `Num`; `String`, `&str`, `Cow<str>` are `Str`); an
  alias or any other path is `unknown`. The table is copied into the CLI with a test against
  `locksley/src/js.rs` (the runtime crate is not a dependency of the CLI). Plus `server` and
  `local` (`_`) marks. Uses are `$name` (`js!`, `data-bind=$name`) and keys that name a
  signal (`data-indicator:busy`, converted as Datastar does: `my-key` is `myKey`). A name
  that two structs declare is one entry; text shows each different kind (`$open: Bool | Str`),
  JSON has `struct`, `type`, `signal_kind`, `server` and `local` in each declaration.
- **datastar**: the Datastar attributes used, one entry per written name, in JSON also with
  `plugin`, `key` and `modifiers`, quoted names included. Names that the table does not know
  are `check`'s.

Uses in Rust code (`id::PAGE_TITLE`, `id!{ .. }`, `class::X`) are not listed, nor is what
`macro_rules!` macros write, nor a signals struct in another macro (`cfg_if!`). What cannot be read makes the list incomplete, so it
says so on stderr and the exit status is 2, as for a file that cannot be read: a template,
`js!` or `ids!` with syntax errors or over the size limits, or a file that `syn` cannot parse
(its signals are missing). Only what can hide a name of the kinds asked for counts.

What it is for: an agent asking "which ids exist, which signals can I read, what kind is
`$cart_total`" gets the answer in one call instead of grepping four modules. Unused
declarations are not listed specially: rustc's `dead_code` already reports them.

## 6. `--strict-html` (part c)

`locksley check --strict-html` (or `strict_html = true` in `locksley.toml`) turns on one
lint, `unknown_element_or_attribute`. The lint is `allow` in the registry. The key is short
for `deny`, below `[lints]`, so a project can lower it there; the flag is short for
`-D unknown_element_or_attribute` in its place among the flags (Q39):

- Elements: the HTML elements (WHATWG, pinned date) plus custom elements (a hyphen in
  the name). Attributes: global attributes, the element's own, `role`, `data-*` (checked by the
  Datastar rules when `datastar` is on), `aria-*` against WAI-ARIA 1.2 states and
  properties. Event handler attributes are the value checks' (`inline_handler`). Quoted
  names stay the escape hatch. Obsolete names are known names. Attributes of custom elements
  are not checked. Names compare without regard to case, as in the HTML parser.
- **SVG** (Q10). Apps inline icons (`svg` with `path`, `circle`, `rect` and attributes
  such as `viewBox`, `d`, `cx`, `stroke-width`). Inside `<svg>` the SVG 2 element and
  attribute tables apply; an `svg` element's own attributes
  are SVG attributes. MathML (`<math>` and its subtree) is skipped. `foreignObject`, `desc`
  and `title` hold HTML again. The root of a template can stand in an `svg` of its caller
  (`html! { path d=(d); }`), so there both tables apply until an element is in only one.
- Tables: from the `wooorm` packages (`html-element-attributes`, `html-tag-names`,
  `svg-tag-names`, `svg-element-attributes`, `aria-attributes`; MIT). They ship ES
  modules, not JSON, so part c converts them once into text tables in the CLI (one line per
  element, `name: attribute ..`; `cli/src/html/{html,svg,aria}.txt`, read with
  `include_str!`; the conversion recorded in the decision log, no Node at build time), with
  version and source in a header comment and the attribution in `NOTICE` (`cargo deny` sees
  crates, not vendored data). What the standards have and the packages lack is added on lines
  of its own with its source (Q41). A test checks a few known entries; a bump is a deliberate edit,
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

### d: the book's lint reference (done, 2026-12-30)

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

## 13. Part b in detail

What the code asks for beyond sections 2 and 9, read against `3792a9c`.

### 13.1 Where things live

- `locksley_syntax::find` (moved from `fmt/src/find.rs`): `find(source)` returns the
  `Invocation`s of a file (`Template`, `Js`, `Ids`; any delimiter), `nested(&Template)`
  those inside the Rust fragments of a parsed template. `find` does not look into templates,
  but into `js!` and `ids!`, because `fmt` formats an `html!` inside a `js!`. The formatter
  takes the braced templates of `find` only, as today. `Invocation::oversized` holds the
  size limits (`MAX_DEPTH`, `MAX_TOKENS`), which the formatter re-exports.
- `Diagnostic` gets `fix: Option<Fix>` (a new public field, so breaking). Fixes are cut from
  the source, never from the abbreviated help texts. A fix never drops a comment: one that
  would is left out and the finding keeps its help. A replacement that ends in a name gets a
  space before a directly following `#`, quote or letter (`div."panel"#(x)` would become the
  reserved prefix `panel#`), and a moved item always has a space in front of it.
- `locksley_syntax::lint`: `REGISTRY` (name, default level, summary, wrong and right form),
  `Level`, `Finding { lint, diagnostic, anchors }`, `Scope`, `Suppressions`, and the entry
  points `lint` (template), `lint_js` (standalone `js!`), `lint_ids` (`id_family_overlap`).
- `Scope` is what the function around a template says about names: a string (`&str` or
  `String` parameter or local), a float, a `class`/`id` constant, or something else, which
  shadows. The CLI fills it with a `syn` visitor; `@let`, `@for`, `@match` and `@if let`
  extend it in the template. `id_from_string`, `url_from_string`, `class_alias` and the
  float case of `script_style_splice` read it. A template nested in another one gets an
  empty scope: a miss, never a false report.
- `locksley-cli`: `config.rs` (`locksley.toml`), `check.rs` (one file: find, parse, check,
  lint, levels, suppressions), `items.rs` (`syn`: scopes and `local_signal_deserialized`),
  `report.rs` (text and JSON), `fix.rs`, `files.rs` (collecting and atomic writes, from
  `main.rs`), `fmt.rs`.

### 13.2 Commits

Each builds and passes `just check-all`.

1. `refactor(syntax): move the template finder from fmt to syntax`. Done when: the
   finder's tests cover `js!`, `ids!`, the delimiters and nested invocations; the formatter
   corpus is unchanged.
2. `feat(syntax): lints with a registry and suppression comments`: the module with every
   lint but the canonical-form ones. Done when: `syntax/tests/lint.rs` has a firing and a
   non-firing case per lint and per suppression rule, and a test runs each registry entry's
   wrong form (fires) and right form (does not).
3. `feat(syntax)!: make the canonical-form errors lints` (closes #41): the four lints, the
   `check` rules and their five trybuild cases removed, render tests for the spellings that
   now compile, the book rows (as "convention" naming the lint: `sync.rs` knows no third
   mark before part d), and the forgotten-bracket help without the rebuilt list (Q18).
   `family_text` and `hole_text` stay in `check`, which uses them for the errors on families.
   Done when: the spellings render what their literal form renders, and each fix yields the
   literal form.
4. `feat(syntax)!: a fix for misplaced ids and classes`: the head-order `Fix`. Done when:
   `macros` tests show the expansion of the fixed element is the one of the original without
   its error; a comment moves with the item after it, one at the end of an item's line with
   that item.
5. `feat(cli): locksley check with locksley.toml and lint levels`: text and JSON output, item
   lints, levels, suppressions, `max_width` for `fmt`. Done when: `cli/tests/check.rs`
   covers what section 9b lists except `--fix`.
6. `feat(cli): locksley check --fix`. Done when: a fixed file is `fmt --check` clean,
   re-parses and has no new `check` error; a run that reports no waiting fix is followed by
   one that changes nothing; the output says that a fixed name needs its constant and that
   overlapping fixes wait. `fmt` leaves nested templates, `html!(..)` and tab-indented
   templates alone, so a fix there keeps its plain spacing; a file it refuses (`\r`, a byte
   order mark) is not fixed, and the output says so. `locksley check -D warnings` is run
   on an existing app and each finding explained in the log.

A file that lexes but that `syn` cannot parse is checked without scopes and item lints.

Cleanup: decision records (0003, 0004, 0005, 0009 and a new one for the CLI), book (`reference/coming-from-maud.md`, `classes-and-ids.md`,
`crates-and-features.md`, `formatting.md`; a short section on `locksley check`, the lint
reference being part d), ARCHITECTURE.md, AGENTS.md, READMEs, ROADMAP.md.

### 13.3 Calls

- **Q26. A quoted Datastar name with a string value** (`"data-on:click"="save()"`): not
  reported. Q22 is the later decision and the unquoted form with a string is a compile
  error, so 2.6's "help only" for string values does not apply.
- **Q27. What a suppression covers**: findings of the thing that starts right after the
  comment: an element's whole head (also when it wraps), one attribute, a splice in a
  `script`, a struct or its field, an `ids!` entry, a statement in a `js!`, or the Rust
  statement with a standalone `js!`. Not the
  element's children, also when they stand on the same line: a new finding inside must not
  be hidden, and formatting must not change what is covered. One mechanism, by source
  position, for templates and items (2.4 had two).
- **Q28. An `allow` without a reason does not suppress**: the reason is required (Q4), and a
  deny-level finding must not become one warning.
- **Q29. `-D warnings` is applied last**: a lint at `allow` stays off, one at `warn`
  becomes a denial wherever the flag stands, as in rustc.
- **Q30. Nested templates** (`(html! { .. })` in a template) are checked, since the macro
  checks them, although `fmt` leaves them alone.
- **Q31. Without `datastar`, standalone `js!` is not looked at**: the macro does not exist
  then, and another crate's `js!` is likely.
- **Q32. `constant_splice` has a fix only where it is certain**: for a bare `id::X` or
  `class::X` (`crate::admin::id::X` may be another module than the one in scope), and for
  `id=(..)` and `class=(..)` only without a named attribute before it and without another id
  or class, where the literal form would be misplaced or render something else. Otherwise the
  help shows the literal.
- **Q33. `Trusted(format!(..))` is reported** by `script_style_splice` although it is a
  macro call: the book names it as the mistake.
- **Q34. `strict_html`** is an unknown key until part c adds it: accepting a key that does
  nothing would be worse than the error, and part c comes before a release documents it.
- **Q35. A renamed lint's successor** (2.2) has no mechanism yet: no lint was renamed. An
  unknown name gets "did you mean".
- **Q36. `id!` in Rust code** is not checked by the CLI: 2.1 names templates, `js!` and
  `ids!`.

## 14. Part c in detail

What the code asks for beyond sections 5, 6 and 9, read against `42b8243`.

### 14.1 Where things live

- `cli/src/elements.rs`: one walk over the elements of a template (blocks, `@if`, `@for`,
  `@while`, `@match`), which passes a context from an element to its children. `list` and
  strict HTML use it; the lints of `syntax` keep their own walk, which follows scopes.
- `cli/src/list.rs`: arguments, collecting, joining declarations with uses, output.
  `cli/src/items.rs` also returns the declared signals.
- `cli/src/html.rs`: the lint, the tables and their lookup. In the CLI, not in `syntax`, so
  that the macros do not carry the tables.
- `syntax`: the registry's row, `datastar::did_you_mean` becomes public, and
  `datastar::converted_key` gives what a key names (with the conversion that `check` has).
  Where HTML begins again in an `svg` stays `names::TextContext`'s.
- Shared with `check`: the thread and the lexing of `analyze.rs`, `report::Lines`.

### 14.2 Commits

Each builds and passes `just check-all`.

1. `feat(cli): locksley list`. Done when: `cli/tests/list.rs` pins text and JSON on a fixture
   directory, covers each kind of use and declaration (keys, nested templates, one name in two
   structs or two `ids!`), the kinds with and without `datastar`, incomplete input and exit
   statuses, and compares the kinds with `locksley/src/js.rs`.
2. `feat(cli): locksley check --strict-html`. Done when: firing and non-firing cases for
   elements, attributes, custom elements, `aria-*`, `role`, SVG and `foreignObject`, MathML,
   quoted names, template roots, suppressions, and the key and the flag against `[lints]`; the registry's example fires; an existing app reports nothing
   or each finding is explained in the log; `NOTICE` names the packages.

3. `feat(syntax)!: the registry marks the lints that only the CLI runs`. Done when:
   `registry_examples` names no lint.

Cleanup: 0021 extended, book (`reference/checking.md`, `crates-and-features.md`),
ARCHITECTURE.md, ROADMAP.md, the CLI's README and description.

### 14.3 Complexity ([0019](../decisions/0019-complexity.md))

- 1, a second way: `strict_html = true` and `[lints] unknown_element_or_attribute = "deny"` do
  the same. The switch is what a project looks for; the lint gives levels and suppressions.
- 3, a setting: `strict_html`. It is only a level, so the checker has no mode and no further
  test, doctest or clippy run.
- 4, copies: the kinds of `SignalType` (home `locksley/src/js.rs`; a test compares them),
  because the CLI does not depend on the runtime and the kind is what a `js!` author needs.
  The options `patch` and `server` of the derive (home `macros/src/signals.rs`; a note only).
  The HTML, SVG and ARIA tables (home: the standards); nothing notices when they age (R6).
- 6, heuristics: both tables apply at the root of a template, for components that render a
  part of an `svg` (one that renders a part of a `math` is reported, and needs a
  suppression). A signal's kind comes from the last segment of its type, and a family's use
  counts for each declaration of its shape: the syntax shows no more.

### 14.4 Calls

- **Q37. `--format text|json`**, not `--json`: `check` has it. `declared` is a list of places
  shaped like `uses`, since two modules can declare the same name.
- **Q38. `list` needs `datastar`** as `check` does, for one meaning of the setting. Asking for
  what is off is an error, not an empty list.
- **Q39. The switch is a level**, not a mode: a level set in `[lints]` alone also turns the
  lint on, so no setting is silently without effect, and the flag beats the config.
- **Q40. Case is ignored**, also in SVG: the HTML parser corrects `viewbox` to `viewBox`.
- **Q41. Additions to the packages**: compared with the HTML Standard (21 December 2026) and
  SVG 2, including the obsolete attributes that the HTML Standard lists; plus RDFa (`meta
  property` of Open Graph), `input capture` (HTML Media Capture) and the `xml`, `xmlns` and
  `xlink` attributes that the HTML parser knows in SVG.
- **Q42. The SVG table is the package's**, which also has SVG 1.1 and Tiny 1.2: an obsolete
  name is not an unknown one, as in HTML.

## 15. Part d in detail

Section 7 read against `42b8243` (part b).

### 15.1 What exists

- `locksley_syntax::lint::REGISTRY`: `name`, `default`, `summary`, `example` (`input`,
  `wrong`, `right`). `syntax/tests/lint.rs`, `registry_examples`, runs every wrong and right
  form; `cli/tests/check.rs` does so for `local_signal_deserialized`.
- `book/src/reference/checking.md`: how to set levels, suppress and fix. It names no list of
  lints.
- `book-tests/tests/sync.rs`, `rule_tables_agree_with_the_code`: reads the rule tables of
  "Coming from Maud". A row is **enforced** or a "convention"; 15 conventions name a lint, or
  one exists for them. All wrong forms of conventions and all right forms compile in the file.
- `book/src/llms-preamble.md` names "Coming from Maud" only. The rows of 4.3 are already
  **enforced** with their cases (part a), and part b removed the rows' trybuild cases of 2.7.
- `book-tests` does not depend on `locksley-syntax`.

### 15.2 The chapter "Lints"

`book/src/reference/lints.md`, after "Checking" in `SUMMARY.md`, with three parts:

1. An introduction by hand: what a lint is, that "Checking" says how to set a level, allow one
   finding and fix.
2. The generated list, between `<!-- lints:begin .. -->` and `<!-- lints:end -->`. One
   `###` heading per lint, so that `lints.md#polling` is a link target:

   ````text
   ### `polling`

   `warn` by default: `data-on-interval` that calls `@get` or `@query`.

   ```text
   // wrong
   div data-on-interval__duration.60s=js!{ @get(Stock, signals = none) } {}

   // right
   div data-init=js!{ @get(StockStream, signals = none) } {}
   ```
   ````

   An example with `Input::Ids` is shown as `ids! { .. }`.
3. "Not lints", by hand: the dropped candidates 10, 11, 16 and 18 with their reasons, one
   line each.

The test `lint_reference_is_the_registry` (in `sync.rs`) renders the list from `REGISTRY` and
compares. With `LOCKSLEY_BLESS=1` it writes the file. It fails with:

```text
the lints in book/src/reference/lints.md are not those of the registry (syntax/src/lint/registry.rs).
Run `LOCKSLEY_BLESS=1 cargo nextest run -p locksley-book-tests lint_reference` and review the diff.
```

So a new registry entry fails until that command has run, and needs nothing by hand. A new
variant of `Input` does not compile in the renderer until it is handled. `just bless` runs the
command too, before the runs over the whole workspace, which contain the test.

### 15.3 The mark **lint**

A row that a lint reports starts its third cell with

```text
**lint** [`polling`](lints.md#polling), `warn` by default
```

and may go on after it. `rule_tables_agree_with_the_code` checks for each such row:

- the cell starts with exactly this text for a lint of the registry, so name, link and
  level are right;
- the lint reports each wrong form (`locksley_syntax::lint::lint`, feature `datastar`);
- no lint reports a right form;
- the wrong form compiles in `sync.rs`, as for a convention.

A form in a table may have no body: the test parses it as it is, then with ` {}` after it, and
fails if neither parses. The forms are the rows' own: there is no second list of cases (comment
on #6). `user_string` is a `&str` parameter, as in the function that compiles the row
(`Scope::of_function`, so `book-tests` gets `syn` as a dev-dependency). Only the right forms of
these rows are linted: `data_show_without_hidden` reports some of other rows.

A "convention" is what is left, and the test asserts that no lint reports its wrong form: a
lint that starts to do so asks for the mark. Only `iframe srcdoc="<p>Hi</p>"` stays one.

"Datastar with Locksley" has no tables; its rules on loop indexes, polling and client routing
get the link to their lint, and "Formatting" names `spaced_dot_in_name` (left to part d by part
a). A test checks that every link to `lints.md#name` in the book names a lint. Both chapters'
introductions say what the mark means.

### 15.4 The sample `locksley.toml`

`cli/tests/check.rs` runs `locksley check --config` with each `toml` block of
`checking.md` (at least one): the parser is in the binary crate, which `book-tests` cannot reach.

### 15.5 Commits

1. `feat(syntax)!: the lint registry says which lints have a fix` (QD4). Before the book, whose
   test reads the field.
2. `docs(book): a lint reference generated from the registry`: 15.2, 15.4, `SUMMARY.md`,
   `book-tests/src/lib.rs`, the preamble of `llms.txt`, `just bless`. Done when: removing or
   changing a registry entry fails the test with the message above, blessing repairs it, and
   `just book` lists the chapter in `llms.txt`.
3. `docs(book): mark the rules that a lint reports`: 15.3. Done when: a wrong lint name, a
   wrong level, a wrong form that the lint does not report and a right form that a lint
   reports each fail the test (tried by hand).

Cleanup: 0021 (the decisions), ARCHITECTURE.md ("A lint"), AGENTS.md (`just bless`, the
chapters), ROADMAP.md. The plan stays unless part c is done.

### 15.6 Complexity

Question 4, a fact in two places: `fixable` in the registry repeats that a lint's code gives a
fix. The list of lints needs it without running them. `registry_examples` fails when a fixable
lint's example has no fix, and `Finding::fix` asserts in debug builds that a lint that gives a
fix is marked.

Not counted: the marks repeat a lint's name and level, but in the book, which question 4 of 0019
leaves out, and the test compares them.

### 15.7 Calls

- **QD1. A chapter of its own**, not a section of "Checking": the list has 23 entries and
  grows with part c, and "Checking" stays readable.
- **QD2. Sections, not a table**: some examples have several lines or a `|`, and a heading is a
  link target.
- **QD3. The row `button "data-on:click"="save()"` becomes `"data-on:click"=(save)`**: the lint
  does not report the string value (Q26), so the row could not carry the mark. The cell says so.
- **QD4. The list says which lints are fixable** (revised by the user, 2026-12-30): from the
  registry's new field `fixable`. Tests and an assertion compare it with the
  fixes that the lints give (15.6).
- **QD5. In "Datastar with Locksley" only the link is checked**: its rules are prose without
  forms, and `registry_examples` runs the forms of the lints they link to.
- **QD6. The test sees only the branch it runs on**: if parts c and d are both green before
  either merges, `main` can have a lint without its section. Whoever merges second rebases and
  runs the tests first.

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

### Part b (#4, #41)

Status: done; the user accepted the log on 2026-12-30.

Complexity ([0019](../decisions/0019-complexity.md)), the questions answered with "yes":

- **B1.** **(visible)** 1, a second spelling: `.(class::X)`, `#(id::book__(x))`, `for=(#a)` and
  `for=#(x)` compile (#41), since rejecting them is a matter of style (0002, question 2 of
  0019). The lints keep one form.
- **B2.** **(visible)** 3, settings of Locksley's own: `locksley.toml` and lint levels. Projects differ
  on which findings they accept (Q16, Q24), and flags alone would have to be repeated in the
  editor, in CI and by hand. No additional test, doctest or clippy run.
- **B3.** **(visible)** 4, a fact in two places: `datastar` in `locksley.toml` repeats the cargo
  feature. The CLI reads files, not the crate graph (features can come from any crate in a
  workspace). Only the output shows a difference: Datastar names go unchecked, or plain
  `data-*` names are errors.
- **B4.** **(visible)** 6, heuristics and an escape hatch: `class_alias`, `id_from_string`,
  `id_from_loop_index`, `url_from_string` and `id_family_overlap` guess from the source, so
  they are lints at `allow` or `warn`, and a comment with a reason suppresses one.
- **B5.** **(visible)** 7, something new to know: the canonical spellings of #41 are enforced only by
  `locksley check`, which a project has to run in CI.

On the merged branch `check.rs` has 1817 lines (2105 on `main`) and `compile_fail/` 56
cases (61).

Commit 2 (lints):

- **B6.** `Finding` is a type of its own with byte ranges, not a `Diagnostic`: suppressions, output
  and fixes work on source positions, which tokens in the macro do not have.
- **B7.** `id_family_overlap` lives in `syntax` with the other lints, not in the CLI.
- **B8.** **(visible)** A name bound by a pattern in a match arm or `if let` hides the outer one, so
  parse-and-shadow code (`Ok(id) => id`) is never reported as a string.
- **B9.** **(visible)** `id_from_loop_index` looks at element ids only. It accepts only adapters
  after `.enumerate()` that keep the items (`skip`, `rev`, ..), not any adapter (2.5): after
  `map` or `zip` the first element is something else. Expressions that bind names of their
  own (closures, `match`) are not looked at, nor is `ids[i]`, which can be the key.
- **B10.** **(visible)** `id_from_string` also covers `id=(..)`.
- **B11.** **(visible)** `url_from_string` reports what *starts* with a string: a route with
  `"#reviews"` or `"?page="` after it is typed. Fragments, queries, `http(s):`, `mailto:` and
  `tel:` are not pages of the app and are not reported.
- **B12.** **(visible)** `script_style_splice` reports `Trusted` around `format!`, a field, or
  something made of them; a local or a function call may hold the app's own code.
- **B13.** **(visible)** In `script type="text/template"` only `Trusted`, nested scripts and
  split tags are reported: the content is HTML, and the book recommends `html!` there.
- **B14.** **(visible)** A comment before an `if` in `js!` covers its condition, not its blocks, like
  an element and its children.
- **B15.** Accepted nits: `quoted_datastar_name` re-parses the head per quoted name (300 of them on
  one element take half a second); a suppression after a block comment on the same line has
  no effect.
- **B16.** Accepted nit: a comment before `@if` or before the pattern of a match arm covers nothing
  (Q27), without a hint. The book section says where the comment goes.

Commit 3 (canonical forms):

- **B17.** **(visible)** Splices of constants and families, lists of one and `attr=#(x)` compile.
- **B18.** **(visible)** The forgotten bracket's help shows `attr=(#first #second)`, also where the same
  id is written twice (it used to be left out there, since the rebuilt list was invalid).
- **B19.** **(visible)** A constant whose literal rustc does not lex (`class::X_2E`) is not reported.
- **B20.** `constant_splice` and `family_splice` do not look into `js!`: the check never did, and
  2.5 does not name it.
- **B21.** `id=(id::book__(x))` is reported like `id=(id::X)`: 2.5 names only the constant.
- **B22.** **(visible)** `(#a #(id::A))` compiles: the check does not read constants back. The lint
  says that the list names `#a` twice and offers no fix.
- **B23.** Q32 narrowed: a class does not stand in the way of an `id=(id::X)` fix, nor an id in that
  of a class.
- **B24.** On one value there is one finding: the literal's lint comes before `id_list_of_one` and
  `spliced_id_reference`, whose fix would only lead to it.
- **B25.** The renders of these spellings are pinned in `locksley/tests/id_lists.rs`.

Commit 4 (head order):

- **B26.** `check` gets the source text for the fix from the lossless printer instead of a new
  parameter: only the CLI needs it, and only where there is an error to fix.
- **B27.** **(visible)** A comment at the end of an item's line moves with that item, any other with
  the item after it; comments before the body stay there.

Commit 5 (`locksley check`):

- **B28.** **(visible)** `fmt` reads `locksley.toml` and takes `--config FILE` too, so a broken file
  stops both commands.
- **B29.** **(visible)** Wrong arguments print the message and a pointer to `--help`, not the whole
  usage, which buried the message.
- **B30.** **(visible)** Without findings `check` prints nothing, as `fmt` does.
- **B31.** **(visible)** `check --help` lists every lint with its default level.
- **B32.** **(visible)** `local_signal_deserialized` is silent where serde reads the request anyway:
  an `Option` field, `#[serde(default)]` on the field or the struct, and `from` or `try_from`
  on the struct (2.5 names only `skip` and `skip_deserializing`).
- **B33.** **(visible)** A comment before a Rust statement covers a `js!` in it, but not a template in
  it (Q27): a template is many things.
- **B34.** **(visible)** A macro body too large to parse is an error, so that nothing passes unseen.
- **B35.** Names in scope are only known for macro calls that `syn` sees. A template inside another
  macro (`vec![html! { .. }]`) or another template is linted without them, since the outer
  macro can bind names.
- **B36.** `cli/src/main.rs` is split into modules; the finder's stack size and the lexer's error text
  have one home each (`find::STACK_SIZE`, `FileError::lex`).
- **B37.** Accepted: a comment before a statement does not reach a `js!` inside another macro
  (`vec![js!{ .. }]`) or a `@let`; there it stands in the `js!`.
- **B38.** Accepted: about 100,000 prefix operators in a row (`!!!..`) overflow the stack in `syn` and
  end the run.

Commit 6 (`--fix`):

- **B39.** **(visible)** Overlapping fixes do not wait for the next run (2.6): `--fix` goes on in
  rounds until none is left, compile errors first. A round that would add a compile error
  is not applied, and the findings that stay say so.
- **B40.** **(visible)** Only findings that are reported are fixed: neither a lint at `allow` nor a
  suppressed finding.
- **B41.** **(visible)** What was fixed goes to stderr, so that stdout stays the findings that remain
  (and JSON).
- **B42.** **(visible)** A file with `\r` or a byte order mark that has something to fix ends with exit
  status 2, as in `fmt`.
- **B43.** **(visible)** Accepted: the fix of `id=(id::X) class=(class::C)` changes the order of the
  rendered attributes (`class` before `id`), which a snapshot test of an app can show.
- **B44.** Only the templates that a fix changed are formatted (`locksley_fmt::format_changed`).

Final review:

- **B45.** **(visible)** A bare `html!` or `html_lazy!` that a `use` binds to Maud's
  (`use maud::html`, `maud::*`) is not Locksley's, for `check` and for `fmt`: an app that
  converts step by step got false errors, and `--fix` would have edited Maud templates. Each
  of the two names is looked up on its own. Scopes follow Rust: a macro imported by name goes
  before `*`, and a module sees the code around it only through `super`. Where a `#[cfg(..)]`
  decides which macro it is, the template counts as Locksley's.
- **B46.** Accepted: Maud's macro is not recognised when its `use` is in another file or
  does not name `maud` (a re-export, `#[macro_use]`, a renamed crate, `use crate::html`),
  when the `use` that brings it in is behind a `#[cfg(..)]` or written in a rare way
  (`r#maud`, `self::super`), when `super` stands in a function or goes over two modules,
  next to another import of the same name, or nested in a template of Locksley's; `check`
  then reports it and `--fix` edits it. The other way round, `use locksley as maud` hides
  Locksley's templates.
- **B47.** Accepted: a suppression comment in a place where nothing starts after it (behind an
  element, or as `/* .. */`), or before one option of a backend action, has no effect and no message; the finding stays visible.
- **B48.** Accepted: the search for suppression comments takes quadratic time on a single
  extremely long comment line.
- **B49.** **(visible)** A constant or family of another module (`#(crate::admin::id::PANEL)`,
  `.(theme::class::X)`) is not reported: `#panel` always means the `id` module in scope, so
  there is no literal to write (orchestrator's call; it replaces the part of Q32 about longer
  paths). Only `id::X` and `class::X` are, by `constant_splice`, `family_splice`,
  `constant_in_class_splice` and `class_alias`.

Acceptance: `locksley check --datastar -D warnings` on an existing app (more than 200
templates) takes half a second in a debug build, reports no compile error and two findings,
both right, and `--fix` changes nothing:

- `id_family_overlap`: a family with a `&'static str` part can render the ids of a family
  that has a word in its place (`row-(&'static str)-(i64)` and `row-link-(i64)`). It is true
  only if the app passes that word; another word or a suppression ends it.
- `script_style_splice`: already escaped `Html` as the content of a `script`. `Trusted(..)`
  says the same and is what the element takes.

### Part c (#5)

Status: cleanup; the user accepted the log on 2026-12-30, with one change to entry 11 (C23).

Complexity ([0019](../decisions/0019-complexity.md)), the questions answered with "yes":

- **C1.** **(visible)** 1, a second way: `strict_html = true` (or `--strict-html`) and the level `deny`
  of `unknown_element_or_attribute`. The switch is what a project looks for, the lint gives
  levels and suppressions.
- **C2.** **(visible)** 3, a setting: `strict_html`. It only sets a level: no mode in the checker, no
  additional test, doctest or clippy run.
- **C3.** 4, copies: the kinds of `SignalType` (a test compares them with the runtime), the options
  of `derive(Signals)` (a note), and the HTML, SVG and ARIA tables (nothing notices when they
  age; R6).
- **C4.** **(visible)** 6, heuristics: at the root of a template HTML and SVG names are both accepted; a
  signal's kind comes from the last segment of its type; a family's use counts for each
  declaration of its shape.

Commit 1 (`locksley list`):

- **C5.** **(visible)** `--format text|json` as in `check`, not `--json`, and `declared` is a list of places
  (Q37).
- **C6.** **(visible)** `list signals` and `list datastar` without `datastar` are an error that names the
  setting; without a kind only classes and ids are listed (Q38).
- **C7.** **(visible)** A list that can miss a name of the kinds asked for says why on stderr and ends with
  exit status 2.
- **C8.** **(visible)** Keys count as uses: `data-indicator:busy` of a signal, `data-class:active` of a class,
  converted as Datastar does. `datastar::converted_key` and `check` share the conversion.
- **C9.** **(visible)** A quoted class is split at spaces; a quoted id is listed as written.
- **C10.** **(visible)** An id family that two `ids!` declare with different types is two entries with the
  same uses; a signal that two structs declare is one entry with both kinds.
- **C11.** **(visible)** Not listed: uses in Rust code (`id::X`, `id!{ .. }`), so "0 uses" does not mean
  unused (rustc reports that), what `macro_rules!` writes, signals structs in another
  macro, and the values of `class=..` and `id=..`.
- **C12.** Accepted nits: a file with a shebang line counts as one that `syn` cannot parse;
  `did_you_mean` becomes public one commit before its use.

- **C23.** **(visible)** (user, 2026-12-30, changes C11) The output says that uses in Rust code, in
  `macro_rules!` and in the values of `class=..` and `id=..` are not counted, as examples:
  strings (`href="#menu"`, `Trusted(..)`) and a macro imported under another name are not
  counted either. The text says it once at its end, whenever it lists something, since every
  count can be too low; JSON with `"uses_complete": false` in each object, because a reader of
  JSON Lines sees no line but its own. The field is always false today.

Commit 2 (`--strict-html`):

- **C13.** **(visible)** The key sets the level below `[lints]`, the flag is a `-D` (Q39). Setting the lint's
  level alone turns it on too.
- **C14.** **(visible)** The case of names is ignored, also in SVG (Q40).
- **C15.** **(visible)** Obsolete names are known, in HTML and SVG (Q42).
- **C16.** **(visible)** ARIA is 1.2, as planned: `aria-description` and `aria-braillelabel` (1.3, a draft) are
  reported, and so is what only browsers define (`webkitdirectory`, `controlslist`). Quotes
  are the way out.
- **C17.** **(visible)** Attributes of a custom element are not checked, nor those of an unknown element.
  In an element with a quoted part in its name, HTML and SVG names are accepted.
- **C18.** **(visible)** Accepted: a template whose root is a part of a `math` is reported, and needs a
  suppression.
- **C19.** The tables are text files, one line per element, not Rust arrays: `rustfmt` would write
  one name per line. Converted once by a throwaway script from the ES modules of
  html-tag-names 2.1.0, html-element-attributes 3.5.0, svg-tag-names 3.0.1,
  svg-element-attributes 2.2.0 and aria-attributes 2.0.1; attributes of `*` are left out of the
  SVG rows. The additions come from a comparison with the indices of the HTML Standard and SVG 2
  and with the HTML Standard's list of obsolete attributes (Q41).
- **C20.** The lint is in the CLI, so the macros do not carry the tables.
- **C21.** **(visible)** The help to quote a name is given only for one that no element has: quotes also
  turn off the check of a URL. An attribute of other elements is named before a guess at a
  misspelling.

Commit 3 (`cli_only`):

- **C22.** A lint that only the CLI runs says so in its registry entry (`Lint::cli_only`), so the
  test of the examples skips none by name; it checks the mark both ways. A new public field,
  so breaking.

Acceptance: on an existing app (more than 200 templates) `locksley check --datastar
--strict-html` reports no unknown name, and `locksley list` lists more than 400 names in under a second
in a debug build.

### Part d (#6)

Status: done; the user accepted the log on 2026-12-30, with a change to D3.

Complexity ([0019](../decisions/0019-complexity.md)): question 4, `fixable` in the registry repeats
what a lint's code does; the list needs it, and a test compares the two.

- **D1.** **(visible)** "Lints" is a chapter of its own, with one heading per lint, so that each can
  be linked (QD1, QD2).
- **D2.** The list between the two marks is generated; only the introduction and "Not lints" are
  written by hand. A new registry entry fails the test until the `LOCKSLEY_BLESS=1` command that
  the message names has run. The test sees only its own branch (QD6).
- **D3.** **(visible)** The list marks the lints that `--fix` can fix (vetoed, 2026-12-30; it was
  left out before). The example of `quoted_datastar_name` has a `js!` value, since the fix does
  not apply to a splice.
- **D4.** **(visible)** The mark in a table is the lint's link and its default level, in exactly one
  wording, so the test holds both.
- **D5.** **(visible)** The row `"data-on:click"="save()"` became `"data-on:click"=(save)`: the lint
  does not report the string value, and the row says so (QD3).
- **D6.** **(visible)** The rows of `id_from_string` and `url_from_string` say that the lints report
  only where the syntax shows a string. The test gives `user_string` the type `&str`.
- **D7.** **(visible)** `iframe srcdoc="<p>Hi</p>"` is the one "convention" left. The test fails when
  a lint starts to report it.
- **D8.** "Datastar with Locksley" is prose without forms: its three rules with a lint link it, and
  only the link is checked (QD5). Elsewhere the book links a lint instead of only naming it, so a
  renamed lint fails a test.
- **D9.** **(visible)** The preamble of `llms.txt` names `locksley check`, "Checking" and "Lints", and
  says that it does not replace `cargo check`.
- **D10.** Accepted nit: a link to another heading of "Lints" (`lints.md#not-lints`) would fail the
  link test, which takes every such link for a lint.
