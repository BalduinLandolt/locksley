# Phase: pr

Goal: a PR the user can merge with a rebase.

1. `scripts/check-commits.sh main HEAD` passes (Conventional Commits, no fixups, at most
   72 characters).
2. Push the branch and open the PR: `gh pr create --title "<type>(<scope>): <text>"`
   with a body that says what changed for template authors, links the issue
   (`Closes #<n>`), lists the decision records written, and states that AI agents were
   used.
3. Wait for CI without polling in a loop: one `gh pr checks <n> --watch` in the
   background, then do other work or end the turn. Fix failures with fixup commits,
   autosquash, force-push with lease.
4. Report to the user: the PR link, CI state, anything doubtful. Only the user merges.
