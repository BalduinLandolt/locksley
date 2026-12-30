# 0007. `js!` is a small checked expression language

Status: accepted (2026-12-20; recorded 2026-12-20, when the repository was created;
revised 2026-12-28: options of the backend actions; revised 2026-12-30: all of them, 0022, and filters, 0024)

## Context

Datastar values are JavaScript expressions. Building them from combinator functions is
safe but hard to read; writing them as strings is readable but unchecked and invites
user text into code. Supporting all of JavaScript would mean writing a second compiler.

## Decision

`js!{ .. }` parses a small grammar, deliberately not JavaScript and not feature
complete:

- signals `$name` (constants from `#[derive(Signals)]` structs, gathered in a module
  `signal`), ids `#name`, literals, comparisons (`==` renders `===`), `&&`, `||`, `!`;
- `? :` for values only, `if`/`else` for statements, assignment to signals;
- a fixed typed table of `evt.*`, `el.*` and string members;
- Datastar backend actions with typed routes and options after the route:
  - What it sends is one of `signals = all|none|[$name]`, `form` (the form around the
    element), `form = #id` and `payload = value`; `@get` states one of them. They exclude
    each other, because Datastar ignores all but one.
  - The form is named by an id, never by a selector string, which would be an unchecked id
    reference (0004). An empty quoted id (`form = # ""`) compiles, as `# ""` does
    elsewhere in `js!`, and renders the selector `#`, which fails in the browser.
  - `retry = auto|error|always|never`, all of Datastar's values, and its other options
    ([0022](0022-backend-action-options.md));
- calls of the app's JS functions, `@name(..)` (0012);
- a filter of signals, `include = [$name], exclude = "pattern"`, as a whole value
  ([0024](0024-signal-filters.md));
- Rust values: a chain starting with an identifier other than `el` or `evt` is a Rust
  path or value, any other Rust expression is spliced as `(expr)`. Rust values are
  JSON-encoded (`;` as `\u003b`) and stay data.

Values have kinds (`Bool`, `Num`, `Str`, `Stmts`, `Any`, `Data`, `Filter`) checked by rustc. JavaScript
globals are reserved. Anything outside the grammar is a compile error that points to a
JS file. `html!` takes `attr=js!{ .. }` directly.

## Consequences

- No raw text reaches a `Js`: its constructor is private and the text-producing traits
  are sealed. A Rust `String` is never a statement.
- Where the check reports an error, codegen emits a placeholder of a kind that satisfies
  every rule, so one mistake gives one message.
- `derive(Signals)` declares signals (`#[signals(server)]` for server-only fields,
  `#[signals(patch)]` for checked patches); unused signals are `dead_code`.
- The grammar covers what the pinned Datastar release takes as an option or value. Beyond that
  it grows only when a real template needs it; larger logic goes to a JS file.
