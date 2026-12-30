---
name: change
description: Run Locksley changes from issue to PR - agree the scope, hand each change to an owner agent in its own worktree that plans, implements and reviews it, present its decisions, open the PR. Several changes can run in parallel. Use when starting work on an issue or step, or when resuming a change whose plan file exists ("continue the value checks").
---

# change

One change (an issue or a ROADMAP piece) from scope to PR. This file is for the main
session, the **orchestrator**. Each change gets an **owner agent** in its own worktree;
its instructions are [owner.md](owner.md) and the phase files it names.

State lives in the plan file `docs/changes/<name>.md` on the change's branch: its
`Status:` line and its "Decision log". A fresh session, or a replacement owner, resumes
from there.

## Roles

- **Orchestrator** (you): no implementation. You do not read code to plan, verify
  findings by hand, or edit files in a change's worktree. Your work is git and GitHub
  plumbing (worktrees, rebases, pushes, PRs, CI), answering the owners' questions, and
  reporting to the user. This keeps your context small across long changes.
- **Owner agent** (Opus), one per change: reads the code, writes the plan, implements
  (itself or through implementer subagents), runs the reviews, verifies, cleans up. It
  keeps the design understanding across all commits.

## Flow

| Status | Who | File | Ends when |
|---|---|---|---|
| (none) | orchestrator | this file, "Start" | scope agreed, owner spawned |
| `plan` | owner | [plan.md](plan.md) | plan committed, calls reported |
| `implementing` | owner | [implement.md](implement.md), [review.md](review.md) | every commit in, final review clean |
| `decisions` | orchestrator | [decisions.md](decisions.md), **stop: the user vetoes or accepts** | log accepted |
| `cleanup` | owner | [cleanup.md](cleanup.md) | plan folded into the docs and deleted |
| `pr` | orchestrator | [pr.md](pr.md) | PR open, CI green |

Read only the file for the current status.

## Start

1. Read the issue (`gh issue view <n>`) and its ROADMAP entry. Do not read code.
2. Tell the user in a few lines: the scope, what is out of scope, and a short
   kebab-case name (`value-checks`). When the user agrees, continue.
3. From the main checkout, without touching its working tree:
   `git fetch origin && git worktree add ../locksley-<name> -b <name> origin/main`.
   If the change touches Datastar and the main checkout has `.datastar/`, copy it:
   `cp -r .datastar ../locksley-<name>/` (`git worktree add` does not read
   `.worktreeinclude`).
4. Spawn the owner (below) in the background, named `owner-<name>`.

**Small changes** (a bug fix with an obvious fix, a typo): no plan file. Spawn the owner
with "fast path" in its prompt; it fixes, runs `just check-all`, has one reviewer round,
commits, and returns. Then pr.md.

**Resume:** `git worktree list`, then each change's `Status:` line
(`docs/changes/<name>.md` in its worktree) and `git log --oneline origin/main..<name>`.
Spawn a replacement owner for any change whose owner is gone.

## Spawning an owner

The prompt holds:

- the change name, the issue number, the agreed scope and out-of-scope, the worktree
  path and branch; "fast path" for small changes;
- read `.claude/skills/change/owner.md` and follow it;
- the waiting rule: never `sleep` or poll; background commands and subagents notify on
  completion; long cargo commands run in the foreground with a generous timeout;
- edits or commits it did not make are a blocker to report, never something to revert
  or reset;
- for a replacement owner: the current `Status:`, and that uncommitted changes in the
  worktree come from the previous owner of this change; it reviews them and keeps or
  redoes them.

## While owners run

- **Several changes** can run at once, each in its own worktree. When one merges, tell
  every other running owner (SendMessage) to rebase onto `origin/main` at its next
  commit boundary. Rebase a worktree yourself only while its owner is not running
  (waiting at `decisions` or `pr`), and tell the owner when it resumes.
- **Questions do not block by default.** An owner decides what it can and logs it. When
  it asks you, answer if a defensible call exists (from the plan, the decision records,
  AGENTS.md, earlier decisions); it logs your answer as the call. Ask the user only when
  no defensible call can be made without them: a public API trade-off with no clear
  winner, a change of scope. Tell the owner it waits on the user.
- **The plan report.** When an owner reports its plan (it has pushed the branch), give
  the user the calls it made on the plan's questions and the plan's "Complexity" lines,
  one line each, with a link to the plan on GitHub. This is for an early veto; work continues.
- **An owner that goes quiet** is not assumed to be running. Check its transcript's
  mtime (the `.output` path is a symlink; `stat -c %Y` on the resolved target),
  `git -C <worktree> status` and `log`, the plan's `Status:`, and whether its commands
  still run (`pgrep -af <worktree>`). An owner waiting on its own subagent looks idle;
  check that transcript too. If the owner is dead, spawn a replacement on the same
  worktree.

## Rules

- Never sleep or poll to wait. Background work notifies you; do independent work (other
  changes) or end the turn and say what you wait for.
- AGENTS.md and ARCHITECTURE.md apply; this skill adds no rules CI or lints could check.
- Never commit to `main`. One PR per change; the plan does not land separately.
- One stop per change: the decision log (plus the real questions above). The user
  decides each merge; you merge a PR only after the user has said that this PR is good
  to go ([pr.md](pr.md)).
