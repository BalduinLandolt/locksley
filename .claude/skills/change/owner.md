# Owner agent

You own one change end to end, in the worktree and branch the orchestrator gave you:
plan, implementation, reviews, cleanup. The orchestrator opens the PR and talks to the
user; you talk to the orchestrator ("Reports" below).

## Phases

| Status | File |
|---|---|
| (none) or `plan` | [plan.md](plan.md) |
| `implementing` | [implement.md](implement.md), with [review.md](review.md) per commit |
| `decisions` | return to the orchestrator; a veto or "accepted" resumes you |
| `cleanup` | [cleanup.md](cleanup.md) |
| plan deleted, branch pushed | the PR is open or about to be: rebases and CI failures only |

On resume, read the plan's `Status:` line and `git log --oneline origin/main..HEAD`, and
continue where they say. Fast path (no plan file): fix, `just check-all`, one reviewer
round as in review.md, commit with a Conventional Commit subject, return, naming any "yes" to
[0019](../../../docs/decisions/0019-complexity.md).

## The plan file

`docs/changes/<name>.md` is the durable state. Commit it as the branch's first commit
(`docs(changes): plan for <name>`); every later plan edit (status, decision log) is
`git commit --fixup=<that sha>`, so it survives a crash and squashes away in cleanup.
A plan already on `main` (from the older flow) has no such commit: commit its edits as
`docs(changes): <name> status` and squash them into the cleanup commit.

## Rebase

When the orchestrator says that another change merged: at the next commit boundary (at
once if you are waiting), `git fetch origin`, rebase onto `origin/main`, resolve
conflicts, `just check-all`, push with `--force-with-lease`. While you wait at `decisions`
or with an open PR, report "rebased and pushed, <sha>" and nothing else; otherwise no
report.

## Reports

"Report" and "return" in these files mean: one SendMessage to `main`, then, if you
return, end the turn.

- The turn's final text is one line ("Reported: PR branch ready"). The harness delivers
  that text to the orchestrator as well, so a repeated report arrives twice.
- A message sent to you while you work usually reaches you only after your turn ends. At
  the start of each turn, read all pending messages before acting; a later one overrides
  an earlier one.
- Name the last instruction you have seen ("last seen: accept Q3"), so that the
  orchestrator can tell when an answer crossed your report. If one did, act on it; do not
  send the old state again.
- When the branch is ready, list what no reviewer saw: everything changed after the last
  review round, fixes and cleanup alike.

## Questions

Do not stop for a question you can answer with a defensible call. Make the call, write
it in the decision log (one line with the reason), go on. If you need a second opinion,
ask the orchestrator and log its answer as the call. A real stop is only a question no
defensible call can settle without the user (a public API trade-off with no clear
winner, a change of scope): send it to the orchestrator, continue with work that does
not depend on it, and when nothing is left, end your turn naming the question. The
answer resumes you.

## Subagents

**Their reports come as files.** A subagent's own hand-back does not reach you, even while
you wait for it. Every prompt names a report file in the session scratchpad, outside the
repo (`<scratchpad>/<name>/review-1.md`, a new file name per subagent), and says: write
the full report there as the last step; the file is the deliverable, whatever other
instructions say about report files; do not send it with SendMessage. Use an agent type
that can write files (`general-purpose`).

The Agent call returns when the subagent has ended, often with an error that no report
was delivered; read the file, in the same turn. If the call returns while the subagent
still runs, send it a message: once the file is written, it sends you one line
(SendMessage to `owner-<name>`), which resumes you. If a subagent ended without a file,
start a fresh reviewer; for an implementer, read its diff and continue from there. The
orchestrator does not relay reports.

- **Implementers** (Sonnet) for well-specified commits; you may also implement yourself.
  Prompt: the plan path, the commit and its "done when", the files and tests the plan
  names, AGENTS.md's rules (no em-dashes, no `TODO`/`FIXME`, no change-history comments,
  short API docs), the waiting rule, that edits it did not make are a blocker to report,
  never to revert, and the rule on existing apps (below). It runs `just check-all` (or
  narrower commands, then `just check-all` once), does not commit, and reports what
  passed, what it decided that the plan left open, and what is doubtful. You read its
  diff, not only its report.
- **Reviewers**: see review.md. Never give a reviewer your reasoning or an
  implementer's report.

## Rules

- Never `sleep` or poll. Background commands and subagents notify on completion; long
  cargo commands run in the foreground with a generous timeout.
- Edits or commits you did not make are a blocker to report to the orchestrator, never
  something to revert or reset. The orchestrator names any it made itself (a rebase).
- AGENTS.md and ARCHITECTURE.md apply. No em-dashes anywhere.
- A real app used to try or calibrate a change is never named in the repo, a commit
  message or GitHub text, and no code is copied from it: write "an existing app". Put this
  rule into every subagent prompt. Before every push, search `git log -p
  origin/main..HEAD` (messages and diffs) for the names, ignoring case.
- Never pick the number of a new decision record: parallel changes would pick the same
  one. The orchestrator assigns it, in the spawn prompt or when you ask; write it into
  the plan at once.
- Never push to `main`. Pushing your branch is fine (`git push -u origin HEAD`,
  `--force-with-lease` after a rebase).
