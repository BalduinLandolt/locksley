# Phase: plan

Goal: a plan the user can answer, in `docs/changes/<name>.md`.

## Content

Library-centric; examples are generic (a bookshop, "an existing app"). Shape, as in
`docs/changes/value-checks.md`:

1. Header: `Status:`, the issue, the decision records it builds on.
2. Summary: what changes for a template author, in a few bullets.
3. What exists today (files, functions, tests), read from the code, not assumed.
4. The design, with before and after templates and the exact error messages.
5. Where each rule lives (one place per rule; ARCHITECTURE.md invariants).
6. Tests: trybuild cases per rule (file names and forms), render tests, corpus cases.
7. Docs: which book chapters, ARCHITECTURE.md, the decision record to write.
8. Sub-steps and commits: each commit builds and passes `just check-all`; Conventional
   Commit subjects.
9. Risks.
10. **Questions**, numbered `Q1`, `Q2`, ..., each with options and a recommendation
    with its reason.
11. `## Decision log` (empty).

## Steps

1. Write the plan. No em-dashes; short, factual.
2. Run a reviewer subagent on the plan (give it the plan file and the decision records,
   not your reasoning); fix what it finds that is real.
3. Set `Status: planned`. Commit (`docs(changes): plan for <name>`), push, and open a
   draft docs PR so the user can answer there.
4. **Stop.** Tell the user the questions are ready, list them in one line each.

## When the user answers

1. Write the answers into the plan as a "Decisions (user, <date>)" section, one bullet
   per question; where the answer differs from the recommendation, revise the design
   sections too.
2. Set `Status: answered`, amend the docs commit, mark the PR ready. The docs PR lands
   on its own; implementation starts on a new branch from `main` after it merged (or
   from the docs branch if the user says so).
