# 0019. A design says what it costs

Status: accepted (2026-12-30)

## Context

A sweep over the library and the open issues found the same costs several times, each added
by a change that was reasonable on its own: errors that only enforce the preferred spelling
(#41), two forms with different meanings (#47), much machinery for one property (#42), a
cargo feature that multiplies the tests (#43), one fact in several places (#46). No rule
asked what a feature costs.

## Decision

A design answers these questions before it is built. A "yes" is allowed. It takes one line:
what the cost buys, and why the simpler design, or removing something instead, is not enough.

1. Does it add a second way to write something, or a form that looks like an existing one and
   means something else?
2. Does it reject a template that would render correctly, only for its spelling? Such a check
   is a lint; an error needs a reason why a lint is not enough.
3. Does it add a cargo feature, or a mode or setting of Locksley's own? Name the test,
   doctest and clippy runs it adds, if any.
4. Does it add a copy of a rule, table or fact that somebody has to keep in sync? Name its
   home and what notices a difference. The book, snapshots and `.stderr` files do not count.
5. Does it need types, traits or hand-written impls only for one property (never allocates, is
   `Copy`)? Name what is lost without the property.
6. Is it more general than today's cases, a heuristic, or an escape hatch, without a real
   template that needs it?
7. Does an adopter have to know something new to use what exists already?

- **The plan holds the "yes" answers** and the decision log repeats them, so the user can
  veto them before the PR opens. Reviewers look for a "yes" the plan does not name. A small fix
  without a plan names it in the PR description. Rejected: answering every question in every
  plan, which fills plans with "no".
- **Existing features get a sweep before a milestone closes**, started by the maintainer. Its
  question: what makes the library most complicated now, and does it still pay for itself?
  Findings become issues. Rejected: a sweep per minor release, because from 0.1.0 until 1.0
  every release with a breaking commit is one.
- **No budget**, neither lines of code nor a number of features. The rule weighs cost against
  value: the Datastar checker is large because Datastar is.
- **The rule is no reason to leave gaps.** Question 6 is not about covering HTML, SVG or the
  pinned Datastar release in full, nor about closing a hole in a safety rule. Effort alone is
  not a cost. A design that makes normal use silently wrong is not the simpler one.

## Consequences

- Most changes answer "none".
- Nothing enforces the rule mechanically; it depends on the plan, the reviewer and the veto.
- Decisions made before this one stand until a sweep or an issue takes them up.
