# A standing rule on complexity

Status: decisions

Issue: #48. Builds on [0001](../decisions/0001-design-baseline.md) (one form per thing) and
[0002](../decisions/0002-strictness-rule.md) (a new strictness about values is a lint first).
Docs and process only; no library code.

## Summary

- A decision record, `docs/decisions/0019-complexity.md`: the rule and seven questions. Each
  is worded so that a "yes" is a cost, and a "yes" is answered in one line.
- The `change` skill makes it act: a plan has a "Complexity" section with the "yes"
  answers, the user gets them with the plan report, and the reviewers look for a missing
  "yes". A fast-path change names a "yes" in the PR description.
- AGENTS.md has one rule that links the record. CONTRIBUTING.md has the sweep of existing
  features. 0001 and 0002 each get a pointer
  to the record on spelling checks.
- Nothing changes for a template author.

## What exists

- `.claude/skills/change/plan.md`: the plan's content list (11 items) and steps. Step 5
  reports the calls on the questions to the user.
- `.claude/skills/change/review.md`: the reviewer gets the diff and the plan file. The fast
  path (no plan) uses it too.
- AGENTS.md "Rules" and CONTRIBUTING.md "Changes and plans" say nothing about cost. There is
  no release checklist in the repository.

## Design

The questions, each with the pattern from the issue that it must catch:

| Question (short) | Catches |
|---|---|
| a second way to write something, or a look-alike with another meaning | #47, #41 |
| a template rejected only for its spelling | the errors of #41 |
| a cargo feature, mode or option | #43 |
| a copy somebody has to keep in sync | #46, the escape function, the URL scheme rule |
| machinery for one property | #42 |
| generality or a heuristic without a case | `AttributeTable` (#30), the lints of #4 |
| something new an adopter must know for what exists already | the trap of #47 |

"What could be removed instead?" is not a yes/no question; it is part of answering a "yes".

One home per fact: the questions are only in the record; the skill, AGENTS.md and
CONTRIBUTING.md link it.

## Complexity

None of the questions applies to the library. The process gets one more plan section, "none"
for most changes; without it the rule would depend on the reviewer alone.

## Commits

1. `docs: weigh complexity when designing and reviewing features`: the record, the skill,
   AGENTS.md, CONTRIBUTING.md. Done when `just check-all` passes and the links resolve.

## Risks

- The rule turns into ceremony. Against that: only a "yes" is written down, in one line.
- The rule is used to cut wanted scope. Against that: the record says what it is not for.

## Questions

- **Q1. Checklist in every plan, or guidance for the reviewer?** Options: (a) every plan
  answers every question; (b) the plan names only the "yes" answers, and the reviewer looks
  for missing ones; (c) the reviewer only. Call: (b). (a) fills plans with "no"; with (c)
  the cost is found after the code is written.
- **Q2. When does the sweep of existing features run?** Options: (a) before each minor
  release; (b) before a milestone closes. Call: (b). From 0.1.0 on every release
  with a breaking commit is a minor one, so (a) could mean a sweep every week. For 0.1 both are the same.
- **Q3. A budget, for example a decision record for each cargo feature?** Call: no. The
  "yes" is in the decision log, where the user can veto it, and a design decision gets a
  record in any case.
- **Q4. "Is there a real template that needs it today?"** The issue's draft would also hit
  complete coverage of the pinned Datastar release, which is wanted. Call: the question is
  about generality, heuristics and escape hatches; covering the domain is exempt.
- **Q5. Machinery for one property (#42)** is in the issue's patterns but not in its draft
  questions. Call: add the question.
- **Q6. Is an error on spelling alone always a lint?** Options: (a) say so for new checks;
  (b) for all. Call: (a), with room for a stated reason. Head order (0005) stays an error;
  the existing ones move with #41.
- **Q7. The issue's question on cost outside the code** (book pages, pinned messages, corpus
  cases). Call: narrowed to what an adopter must know for features that exist already. Every
  feature needs a book page and tests, so the wide form is always a "yes".

## Decision log

Nothing here changes what a template author sees.

Complexity: none for the library. The process gets one more plan section, "none" for most
changes.

The rule (0019):

1. A plan writes down only the "yes" answers; reviewers look for missing ones (Q1). A full
   checklist fills plans with "no"; the reviewer alone finds the cost after the code exists.
2. The sweep runs before a milestone closes, started by the maintainer (Q2). Minor releases can
   follow each other within days once each breaking release is one.
3. No budget, and no record required per cargo feature (Q3). The veto on the log is the gate.
4. Covering HTML, SVG and the pinned Datastar release in full, and closing holes in safety
   rules, are exempt from the "real template" question (Q4). Effort alone is not a cost, and a
   design with a silent trap does not count as simpler.
5. A question on machinery for one property is added (Q5). The issue's draft missed #42.
6. A new check on spelling alone is a lint unless a reason is stated (Q6). 0001 and 0002 point
   to this; existing errors are left to 0005 and #41.
7. The issue's question on cost outside the code is narrowed to what an adopter must know for
   existing features (Q7). The wide form is a "yes" for every feature.
8. "What could be removed instead?" is part of answering a "yes", not a question of its own.

Where it acts:

9. The questions are only in 0019; the skill, AGENTS.md and CONTRIBUTING.md link it.
10. The "yes" lines reach the user with the plan report and first in the decision log. A
    fast-path change has neither, so its PR description names them.
11. The sweep is described in CONTRIBUTING.md, "Changes and plans", not under "Releases": it
    hangs on milestones.

Rejected review findings:

12. An exception for plans older than the rule (`cli-check.md`): the reviewer reports only what
    a plan does not name anywhere, and that plan names its decisions.
13. Another trigger for the sweep after 0.1: the later milestones are few and each adds
    features, which is when a sweep has something to find.
