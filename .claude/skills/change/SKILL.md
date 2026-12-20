---
name: change
description: Run one Locksley change from issue to PR - discuss, write the plan in docs/changes/, implement with implementer and reviewer subagents, present decisions, clean up, open the PR. Use when starting work on an issue or step, or when resuming a change whose plan file exists ("continue the value checks").
---

# change

One change (an issue or a ROADMAP piece) from discussion to PR. State lives in the plan
file `docs/changes/<name>.md`: its `Status:` line and its "Decision log" section. A
fresh session resumes from there.

## Flow

| Status | Phase file | Ends when |
|---|---|---|
| (no plan yet) | [discuss.md](discuss.md) | scope and name agreed |
| `discuss` | [plan.md](plan.md) | plan written with numbered questions |
| `planned` | **stop: the user answers the questions** | answers in the plan |
| `answered` | [implement.md](implement.md) | every commit implemented |
| `implementing` | [implement.md](implement.md) | resume at the first missing commit |
| `review` | [review.md](review.md) | reviewer has no critical findings |
| `decisions` | [decisions.md](decisions.md), **stop: the user vetoes or accepts** | log accepted |
| `cleanup` | [cleanup.md](cleanup.md) | plan folded into the docs and deleted |
| `pr` | [pr.md](pr.md) | PR open, CI green |

Read only the phase file for the current status. Set the new status in the plan file
when a phase ends (in `cleanup` the plan file goes away; the PR description carries the
state from then on).

## Start

1. Find the plan: `ls docs/changes/`. If the issue has one, read its `Status:` line and
   go to that phase.
2. Otherwise start with discuss.md.

## Rules for every phase

- Never sleep or poll to wait. Subagents and background commands notify you when they
  finish; do independent work or end the turn and say what you wait for.
- AGENTS.md and ARCHITECTURE.md apply; this skill adds no rules CI or lints could check.
- Never commit to `main`; work on a branch named after the change.
- Two stops only: the plan's questions and the decision log. Everything else proceeds
  without asking, and each choice you make goes into the decision log.
