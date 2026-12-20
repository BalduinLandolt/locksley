# Phase: pr (orchestrator)

Goal: a PR the user can merge with a rebase.

1. `scripts/check-commits.sh origin/main <name>` passes (Conventional Commits, no
   fixups, at most 72 characters). If not, send the failure to the owner.
2. Open the PR from the pushed branch: `gh pr create --head <name> --title
   "<type>(<scope>): <text>"` with a body that says what changed for template authors,
   links the issue (`Closes #<n>`), lists the decision records written, and states that
   AI agents were used.
3. Wait for CI without polling in a loop: one `gh pr checks <n> --watch` in the
   background, then do other work or end the turn. Send failures to the owner; it
   fixes them with fixup commits, autosquashes and force-pushes with lease.
4. Report to the user: the PR link, CI state, anything doubtful. Only the user merges.
5. After the merge: tell the other running owners to rebase (SKILL.md), remove the
   worktree (`git worktree remove ../locksley-<name>`) and delete the local branch.
