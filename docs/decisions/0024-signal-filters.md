# 0024. A filter of signals is `include = ..`, `exclude = ..` in `js!`

Status: accepted (2026-12-30)

## Context

`data-json-signals` and `data-on-signal-patch-filter` took an app's `Expression`
([0006](0006-datastar-in-the-macro.md)), so nothing checked the names in them. Datastar reads an
object with `include` and `exclude`, each a string or a `RegExp`, and reports little: another name
is ignored, `"/^q$/i"` becomes the pattern `^q$/i`, which matches nothing, and a string loses a `/`
at each end.

## Decision

- **`js!{ include = [$q, $page], exclude = r"^user\.name$" }`**: each part is the list of signals of
  [0022](0022-backend-action-options.md) or a regular expression. Rejected: a Rust filter type,
  a second way to name signals; the object of 0022, with double braces and lists that a payload
  must reject.
- **No `Expression`** for the two attributes any more. A filter says all that Datastar reads except
  the flags of a `RegExp`.
- **A regular expression is a string**, literal or from Rust. Fields of an object signal and names
  from data cannot be listed. The trait `PatternValue` keeps out a `Js<Str>`, which may hold a
  signal: Datastar reads a filter without signals.
- **A `/` is text.** The runtime writes `(?:)` next to one at an end, which Datastar would remove.
  Only a literal with the shape of a JavaScript one is an error: it starts with `/`, has a
  later `/`, and only ASCII letters or nothing follow the last one (`"/^q$/"`, `"/^q$/i"`, `"/q/i"`,
  and also `"/api/v"`). The way out is a Rust string in parentheses, `("/api/v")`, in which every
  `/` is text. Signals of `derive(Signals)` have no `/` in their names, so the shape is nearly
  always a mistake. Rejected: `[/]` as the way out, which is ugly for a path; a guess from what
  stands between the slashes, which nobody can predict and which let `"/q/i"` silently match nothing.
- **An unanchored pattern** (`"q"` also matches `subq`) is allowed: `exclude = "password"` is
  sensible ([0002](0002-strictness-rule.md)).
- **Rendered as JSON**, which Datastar reads without evaluating it, so a filter works under a CSP
  without `unsafe-eval`.
- **Traps that compile are lints** ([0021](0021-cli-check.md)), at `warn`:
  - `signal_patch_filter_alone`: `data-on-signal-patch-filter` without `data-on-signal-patch`
    does nothing. Not `deny`, because a handler can be added where the check does not see it.
  - `empty_signal_filter`: `include = []` and `exclude = ""` let nothing through, which is easily
    read as "no restriction".

What it costs ([0019](0019-complexity.md)): `include = [$user]` looks like `signals = [$user]` but keeps
the names in `$user` that start with `_`; the error on slashes also hits a path of that
shape, such as `"/files/"`, which would work and needs parentheses.

## Consequences

- An app with an `Expression` for these attributes rewrites it.
- `(?:)` relies on Datastar removing a `/` at each end of a string. `extract_facts` fails when a
  release stops.
- Nothing notices when a release renames the attributes that `signal_patch_filter_alone` compares.
- A pattern from a Rust value is not checked, and neither is the syntax of any pattern.
