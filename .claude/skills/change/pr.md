# Phase: pr (orchestrator)

Goal: a PR that can be merged with a rebase.

1. `scripts/check-commits.sh origin/main <name>` passes (Conventional Commits, no
   fixups, at most 72 characters). If not, send the failure to the owner.
2. Open the PR from the pushed branch: `gh pr create --head <name> --title
   "<type>(<scope>): <text>"` with a body that says what changed for template authors,
   links the issue (`Closes #<n>`), lists the decision records written, names what the
   owner of a fast-path change reported as a "yes" to
   [0019](../../../docs/decisions/0019-complexity.md), and states that AI agents were used.
3. Wait for CI without polling in a loop: one `gh pr checks <n> --watch` in the
   background, then do other work or end the turn. Send failures to the owner; it
   fixes them with fixup commits, autosquashes and force-pushes with lease.
4. Report to the user: the PR link, CI state, anything doubtful. The user decides each
   merge. When the user says that this PR is good to go, merge it yourself, if CI is
   green on its last commit: `gh pr merge <n> --rebase --delete-branch`. An accepted
   decision log, or a go-ahead given for another PR, is not that. Do not merge a
   release PR (CONTRIBUTING.md) unless explicitly instructed to.
5. After the merge: tell the other running owners to rebase (SKILL.md), remove the
   worktree (`git worktree remove ../locksley-<name>`) and delete the local branch.
