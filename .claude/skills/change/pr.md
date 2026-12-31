# Phase: pr (orchestrator)

Goal: a PR that can be merged with a rebase.

1. `scripts/check-commits.sh origin/main <name>` passes (Conventional Commits, no
   fixups, at most 72 characters). If not, send the failure to the owner.
2. Open the PR from the pushed branch: `gh pr create --head <name> --title
   "<type>(<scope>): <text>"` with a body that says what changed for template authors,
   links the issue (`Closes #<n>`), lists the decision records written, names what the
   owner of a fast-path change reported as a "yes" to
   [0019](../../../docs/decisions/0019-complexity.md), and states that AI agents were used.
3. Wait for CI with one background command (its short retry is no polling loop), then do
   other work or end the turn. `gh pr checks --watch` exits early when the run has not
   started, so resolve the run of the head commit first:

   ```sh
   git fetch origin && sha=$(git rev-parse origin/<name>)
   for _ in $(seq 24); do
     id=$(gh run list --commit "$sha" --workflow CI --json databaseId --jq '.[0].databaseId')
     [ -n "$id" ] && break
     sleep 5
   done
   [ -n "$id" ] && gh run watch "$id" --exit-status
   ```

   When it ends, `gh pr checks <n>` shows every check. No run found: the PR probably
   conflicts with `main` (`gh pr view <n> --json mergeable`), so its owner rebases. A
   cancelled run was replaced by a newer push: repeat this step. Send failures to the
   owner; it fixes them with fixup commits, autosquashes and force-pushes with lease.
4. When CI is green, report to the user: the PR link, what no reviewer saw, anything
   doubtful. The user decides each merge. When the user says that this PR is good to go,
   merge it yourself, if CI is green on its last commit: `gh pr merge <n> --rebase
   --delete-branch`. An accepted decision log, or a go-ahead given for another PR, is
   not that. Do not merge a release PR (CONTRIBUTING.md) unless explicitly instructed
   to.
5. After any merge: tell the other owners to rebase (SKILL.md), remove the worktree
   (`git worktree remove ../locksley-<name>`) and delete the local branch. The CI of
   every other change's open PR ran without the merged change: its owner rebases and
   pushes, and CI runs again (step 3) before you offer that PR for merge. PRs the user
   has already approved together may be merged in a row without that.
6. After the last merge of a row, check CI on `main` as in step 3, with `sha` the head of
   `origin/main` (a newer push cancels the runs of the commits before it). If it fails,
   merge nothing more; the fix is a small change of its own (SKILL.md).
