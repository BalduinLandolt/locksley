# Phase: implement (owner)

Goal: the plan's commits, each checked by an independent reviewer.

On resume, `git log --oneline origin/main..HEAD` shows which commits exist; continue with
the first missing one.

## Per commit

1. Implement it yourself, or hand it to an implementer subagent (owner.md) when the
   plan specifies it fully. Either way, read the diff against the plan before review.
2. Every call made that the plan left open goes into the decision log (one line with
   the reason).
3. Review it (review.md) until no critical findings are left.
4. Commit with the plan's subject (Conventional Commits, at most 72 characters). Fixes
   to an earlier commit are `git commit --fixup=<sha>`. Push.

## After the last commit

1. A final review over the whole branch (`git diff origin/main...HEAD`), as in
   review.md.
2. Tidy the decision log: one numbered line per decision, what was decided and why,
   the "Complexity" lines first, then grouped by commit, including rejected review
   findings and accepted nits. Mark the ones that change what a template author sees (an
   error message, a rendered form, an accepted or rejected template).
3. Set `Status: decisions`, commit (fixup to the plan commit), push, and return to the
   orchestrator with the log, the marked items first. A veto resumes you: implement the
   alternative (this file and review.md for that change), update the log line with
   "(vetoed, <date>)" and the new decision, and return again. "Accepted" resumes you
   with cleanup.md.
