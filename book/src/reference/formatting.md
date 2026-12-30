# Formatting

```text
locksley fmt [--check] [--max-width N] [--config FILE] [PATH...]
```

Formats the body of every brace-delimited `html! { .. }` and `html_lazy! { .. }` (also
`locksley::html!` and `::locksley::html!`) in the given files, or in the `.rs` files
under the given directories (skipping `target` and directories starting with `.`; the
default is `.`). Everything outside those braces stays byte for byte as it is, so it
works alongside rustfmt, which leaves brace macro bodies alone.

- `--check` writes nothing and lists the files that would change.
- `--max-width N` sets the line width (default: `max_width` in
  [`locksley.toml`](checking.md#levels), or 100, as rustfmt). `--config FILE` names the file.
- Exit status: 0 on success, 1 if `--check` found a file that would change, 2 on errors
  (bad arguments or configuration, unreadable files, files with CRLF line endings, templates with syntax
  errors). Problems are printed as `path:line:column: message`.
- A read-only file is reported, not written; a rewritten file is a new file (hard links
  to it keep the old content).

The library behind it is `locksley-fmt` (`format_file` does no I/O).

## What is formatted

The file is lexed with `proc-macro2` (not parsed with `syn`), and every brace-delimited
invocation of `html!` or `html_lazy!` is formatted, wherever it is (also inside other
macro calls such as `vec![html! { .. }]`). The macro path is empty, `locksley::` or
`::locksley::`; other paths (`maud::html!`) are someone else's macro and are skipped.
So is a bare `html!` or `html_lazy!` that a `use` binds to Maud's
([which macros](checking.md#which-macros)).

Not formatted:

- invocations with `(..)` or `[..]` (rustfmt may format their insides, and two
  formatters would fight; Locksley style is braces);
- the bodies of `macro_rules!` definitions;
- templates nested in a splice of a formatted template (the splice is Rust code and
  stays verbatim);
- Rust code inside templates (splices, conditions, patterns, `@let`), which is kept
  verbatim;
- a standalone `js!` outside a template, which is Rust code to the formatter;
- templates indented with tabs (the printer indents with spaces), nested more than 128
  brackets deep or with more than 20000 tokens: reported and left unchanged. Outside
  templates, the file is lexed and searched without recursion, so deep nesting in
  ordinary Rust code is no problem;
- templates with a character between tokens that Rust does not treat as whitespace, such
  as a no-break space (U+00A0): reported and left unchanged.

## Policy

The formatter changes only the whitespace between template tokens and the placement of
comments. It never adds, removes or reorders a token, so it never changes what a
template renders. Reordering an element's head (ids and classes before named
attributes) is a compile error to fix by hand, not a formatting change.

- **Indent.** The base indent is the leading whitespace of the line that holds the `{`.
  The body is indented one level (4 spaces) deeper; the `}` returns to the base indent.
  A body that spans several lines in the source always stays expanded; a one-line body
  stays on one line whenever it fits (`html! { span.av { (x) } }`), so formatting never
  changes the shape of the code around a template. Whatever follows the `}` on its line
  (a `)`, a `,`, a trailing comment) counts toward the width. A one-line body expands
  anyway if it holds a `@match` (never on one line) or a comment (a body holding only a
  comment expands too). An empty body is `html! {}`.
- **Blocks** (element bodies, bare blocks, control flow bodies, attribute value blocks)
  collapse to `{ a b c }` (or `{}`) when every child is inline, the block holds no
  comment and no blank line between children, and the line fits within the maximum
  width. Inline children are string literals, splices, `;`, bare blocks and elements
  whose head is inline and whose body is `;` or a block that collapses; an element with
  a non-empty body only as the block's only child (`li { a href="/" { "Home" } }`).
  Control flow and anything spanning lines are never inline. Otherwise the block
  expands: one child per line (text runs excepted, see below), one level deeper. A `;`
  child attaches to the child before it (`"one"; "two"`).
- **Text runs.** A run is a sequence of adjacent children of a block (or the top level
  of a template) that are each a literal or a splice on one line without a comment
  inside, with no comment and no blank line between them. Anything else ends a run: an
  element, a bare block, control flow, a `;` (it attaches to the piece before it), a
  comment (a trailing one stays on its line), a blank line, and a literal or splice
  that spans lines (it goes on its own line). Where the source has a newline between two
  pieces, the author made a break, and it is kept; only the presence of a newline
  counts, not the indent. In an expanded block each run starts a new line at the
  children's indent, and each further piece follows on the same line after one space
  unless the author made a break before it or the line would overflow; then it starts a
  new line at the same indent (no deeper continuation indent, so a wrap is an author's
  break on the next run and the output is a fixed point). A literal or splice is never
  split; a piece wider than the line overflows on its own line. A block holding an
  author's break inside a run never collapses; a block whose runs are each on one line
  follows the block rule above.
- **Element heads.** Attributes keep their order. A valid head has its ids and classes
  before its named attributes; a misordered one is a compile error (the macro's check,
  which the formatter does not run) and is formatted with the author's order kept.
  Classes directly after the name (or at the start of a nameless element) attach without
  a space (`a.btn.primary`), and so do classes after an id; an id is preceded by one
  space wherever it stands (`div #main.wide`, `a.btn.on[active] #(id)`; `div#main` is a
  reserved prefix in Rust 2021 and later, and one rule reads the same after a word, a
  toggler or a splice); every other attribute is preceded by one space. Togglers attach
  (`.on[active]`, `title=[opt]`), and so do id references (`for=#new-title`; a quoted
  one keeps a space, `for=# "x"`, because `#"` is a reserved guarded string in Rust
  2024). A class after a name that ends in a number keeps a space unless it starts with
  a letter or `_` (`p.mt-2 .(class)`, but `p.mt-2.on`), because Rust reads `2.` as a
  float. Names print glued as written: `-`, `:` and the `.` of Datastar modifier tags
  (`data-on:input__debounce.300ms`) take no spaces. One exception: a space the author
  wrote before a `.` in a `data-` name stays, as one space (`data-ignore__self .card`).
  The `.card` is part of the name, and the space is the only sign that a class was
  meant (without the feature `datastar` the lint
  [`spaced_dot_in_name`](lints.md#spaced_dot_in_name) reports it).
  A list of ids (`aria-labelledby=(#a #b)`) has `(` glued to `=`, the first item glued to
  `(`, one space between items and `)` glued to the last item, and stays on its line in a head that fits. A head that does not fit (or holds a comment or a multi-line
  fragment) wraps: the name and the leading classes and ids on the first line (only the
  first of them if they do not fit), each further attribute on its own line one level
  deeper, and a non-empty body opens with `{` on its own line at the element's indent.
  `{}` and `;` stay on the last attribute line. A last attribute `name=(expr)` or
  `name="text"` (or with `?=`) whose value spans lines does not wrap the head: it
  overflows, like the last argument of a call in rustfmt. The head stays on one line up
  to the value's first line break, and the body follows the value's last line (`a, b)) {
  "x" }`). For that, the head up to that line break has to fit, and so does the value's
  last line with the ` {`, ` {}` or `;` after it and the comma of a `@match` arm (a long
  line in the middle does not count); nothing else in the head may span lines, and no
  comment may stand between the template tokens up to the body's `{` or `;` (one inside
  the Rust expression may). In a wrapped head, a list of ids that does not fit on its
  line (or holds a comment after `(`, between items or before `)`, or a multi-line
  splice item) breaks inside the parentheses: `attr=(` stays on the attribute's line,
  each item goes on its own line one level deeper, and `)` on its own line at the
  attribute's indent; author breaks inside a list are not kept. A head whose only
  movable attribute has a value on one line and would overflow anyway is not wrapped (a
  list of ids counts with its first line, `attr=(`). A line that is still too long
  overflows.
- **`js!` values** (`attr=js!{ .. }`) print on one line when they fit
  (`js!{ $a = 1; @post(Route) }`), with spaces around binary operators, `? :` and `=`,
  `!`, `$`, `@`, `.` and call parentheses glued, `, ` between arguments and `; ` between
  statements. Otherwise the value expands: `js!{` stays on the attribute's line (which a
  head wraps to, also for a single attribute), each statement goes on its own line one
  level deeper with its `;`, and `}` returns to the attribute's indent. An `if` that does
  not fit expands its bodies the same way (`} else {`, `} else if cond {` on one line). A
  backend action with options that does not fit, or that a `//` comment or a Rust value
  breaks, puts the route and each option on its own line; an object or a list of signals
  in it that still does not fit does the same with its items. Any other statement stays on
  one line. Comments between
  statements are placed like comments between block children; comments inside a
  statement keep their place. A signal value (`data-bind=$x`) is glued.
- **Control flow** is always on its own line. An `@if` chain is either on one line or
  fully expanded with `} @else {` on one line; with an `@else` it stays on one line only
  without `@else if` and within 50 chars (rustfmt's `single_line_if_else_max_width`).
  `@for` and `@while` bodies follow the block rule. `@match` puts each arm on its own
  line (`pat if guard => body`), keeping the arm's comma where the source has one.
- **Rust code** inside templates (splices, conditions, patterns, `@let`) is printed
  verbatim. When a fragment spans lines and the line it starts on gets a new indent, its
  continuation lines move by the same number of columns (lines starting inside a string
  literal stay; if a line lacks the spaces to move left, the fragment stays as it is).
- **Comments** are all kept, in order. Between block children, a comment that followed a
  token on the same line stays a trailing comment (a block comment right after `{`
  excepted); any other comment goes on its own line. Elsewhere a comment is separated by
  a space, or by a line break where the source had one (always after a `//` comment). A
  comment in a block expands the block; a comment in a head wraps the head. One blank
  line between children is kept where the source had at least one.
- **Width** is counted in `char`s from the start of the line.

Moving lines changes what `line!()` and `column!()` inside a splice return, as rustfmt's
formatting does for ordinary code.

## Safety

A file that does not lex as Rust is left unchanged and reported. That includes an id glued to
the name or class before it (`section#main`, `p#"x"`), in every edition: since Rust 2021 it is a
reserved prefix. Write a space before the `#`: `section #main`. One valid form is refused too, a
lifetime glued to a string in a macro call (`m!('a"s")`); it needs the space as well.

A template with a syntax error is left unchanged and reported. Every formatted body is
checked before it is used: it parses without diagnostics, its token sequence and its
comments (each with its position among the tokens) equal the original's, the operators in
Rust code stay joined or apart as they were (`. .` and `..` are different tokens), and the
formatter joins no two tokens in a way that rustc rejects (`0x1.(x)`, `section#id`).
Templates are formatted in source order, each against the text formatted before it, and
the file is formatted again until a pass changes nothing, so the result is idempotent; if
that does not settle, the file is left unchanged. A template that fails a check is left
unchanged and reported as an internal formatter error, which is a formatter bug. Code that
rustc rejects before formatting may still be formatted; the result is not guaranteed to
compile.

`format_file` runs on a thread of its own with a large stack (the parser and the printer
recurse per nesting level), which also frees `proc-macro2`'s thread-local source map
after each call, and it turns a panic into an internal error.
