# 0022. The backend actions take every option of the pinned Datastar

Status: accepted (2026-12-30)

## Context

`js!` ([0007](0007-js-scope.md)) knew `signals = all|none`, `form` and `retry` of Datastar's
backend actions. An app that needed a CSRF header, a payload of its own or a longer retry had no
way to write it. Datastar itself checks nothing: a wrong name is ignored, a header the browser
drops is lost, and an `undefined` payload sends every signal.

## Decision

- **Every option of the pinned release** can be written, with Datastar's name and meaning:
  `openWhenHidden`, `requestCancellation`, `retryInterval`, `retryScaler`, `retryMaxWait`,
  `retryMaxCount`, `payload`, `headers`. Times are milliseconds, since a signal or a Rust value
  can stand there and has no unit. The sixth action, `@query`, exists too and reserves its name.
- **What Datastar would lose silently is an error:** a tuning option with `retry = never`; a
  literal `null` for a `Bool`, a number or a header (Datastar reads it as 0 or false, the browser
  sends the text `null`); a name given twice; `__proto__`, which JavaScript takes for the prototype;
  a header that Datastar sets itself or that a browser drops. `User-Agent` is one of those
  because Chromium drops it, although Firefox sends it.
- **Values are not judged** beyond their kind ([0002](0002-strictness-rule.md)): a fraction as
  `retryMaxCount`, or the characters of a header value, are the author's.
- **Objects** `{ name: value }` exist only as the value of `payload` and `headers`. They are not a
  `js!` value, so no other rule has to exclude them. No shorthand, spread or computed name.
- **`payload = json(&value)`** sends a Rust value; only the object can hold signals. `json(..)` has
  the kind `Data`, which goes nowhere but into a payload. `null : json(..)` is rejected: the result
  of `? :` has the first branch's kind, and as `Any` the JSON could be assigned to a signal.
- **A payload value that may be `undefined`** ends in `?? null`.
- **A payload and headers are fixed when the action runs**, as in Datastar. Rejected: getters that
  read the signals again for each repeat. A repeated write should send what the user saw.
- **`signals = [$a, $b]`** becomes Datastar's `filterSignals`. Brackets, because `($a)` is a Rust
  expression in `js!`. A listed local signal is sent, with an `exclude` that replaces Datastar's
  default, which would drop it silently. No "all but these": it would send a signal added later
  without anyone deciding it.
- Rejected: `Accept` in exactly Datastar's spelling, which works. Datastar reads only the types it
  asks for, and a rule that depends on upper case is hard to explain.
- Rejected: `JSON.parse("..")` around `json(..)`, to keep a `__proto__` key. It makes every payload
  harder to read for a key that no real data has.
- **The formatter** breaks an action that does not fit into one option per line.

What it costs ([0019](0019-complexity.md)): a list and a payload can send the same body (the book
says when to use which); two header lists, of which nothing notices a change in the browsers' one;
options that no template needs today, for full coverage of the release.

## Consequences

- An app function called `@query` needs another name.
- A header that a browser starts to drop is unchecked until somebody adds it to
  `FORBIDDEN_HEADERS`. One that is dropped for its value (`X-HTTP-Method-Override: TRACE`) is not
  seen.
- `retryInterval = f64::INFINITY` repeats at once, as the browser's `setTimeout` has it, and a
  `null` built in Rust (`let n = js!{ null }`) is not seen by the check.
- The filters of `data-json-signals` and `data-on-signal-patch-filter` use the list of signals, not
  the objects ([0024](0024-signal-filters.md)).
