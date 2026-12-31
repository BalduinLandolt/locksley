# Phase: plan (owner)

Goal: a plan in `docs/changes/<name>.md` that a replacement owner could implement, with
every open question decided or escalated.

## Content

Library-centric; examples are generic (a bookshop, "an existing app"). Shape:

1. Header: `Status: plan`, the issue, the decision records it builds on.
2. Summary: what changes for a template author, in a few bullets.
3. What exists today (files, functions, tests), read from the code, not assumed.
4. The design, with before and after templates and the exact error messages.
5. Where each rule lives (one place per rule; ARCHITECTURE.md invariants).
6. Tests: trybuild cases per rule (file names and forms), render tests, corpus cases.
7. Docs: which book chapters, ARCHITECTURE.md, the decision record to write, with its
   number (if you have none, ask for it in the plan report).
8. Sub-steps and commits: each commit builds and passes `just check-all`; Conventional
   Commit subjects; a "done when" per commit.
9. **Complexity**: each question of [0019](../../../docs/decisions/0019-complexity.md)
   that the design answers with "yes", one line each, or "none".
10. Risks.
11. **Questions**, numbered `Q1`, `Q2`, ..., each with options, the call and its reason.
    A question no defensible call can settle (owner.md, "Questions") is marked
    "open: asked the user" until answered.
12. `## Decision log`: one line per call made during the work, starting with the
    questions' calls (`Q3: option B, owner call: <reason>`) and the "Complexity" lines.

## Steps

1. Read the issue, the ROADMAP entry, the decision records it touches
   (`docs/decisions/`) and the code it changes (ARCHITECTURE.md's code map says where).
2. Write the plan. No em-dashes; short, factual.
3. Run a reviewer subagent on the plan (the plan file and the decision records, not your
   reasoning; its report comes as a file, see owner.md), which also looks for a "yes"
   missing under "Complexity"; fix what it finds that is real, log what you reject.
4. Commit (`docs(changes): plan for <name>`), push the branch.
5. Send the orchestrator the plan's path, the calls on its questions and the "Complexity"
   lines, one line each. Do not wait for an answer: set `Status: implementing` and go to
   implement.md. A later veto from the user reaches you as a message; apply it like a
   decisions veto.
