# Phase: implement

Goal: the plan's commits, each built by an implementer subagent and checked by an
independent reviewer.

Set `Status: implementing` when you start. On resume, `git log --oneline main..HEAD`
shows which commits exist; continue with the first missing one.

## Per commit

1. **Implementer subagent, in the foreground.** One per commit. Its prompt holds:
   - the plan file path and the commit (sub-step) it implements, with its "done when";
   - the files and tests the plan names;
   - AGENTS.md's rules, and: no em-dashes, no `TODO` or `FIXME` comments, no change-history
     comments, API docs short;
   - the waiting rule: never `sleep` or poll; long cargo commands run in the
     foreground with a generous timeout;
   - that unrecognised edits or commits in the tree are a blocker to report, never
     something to revert;
   - to run `just check-all` (or the narrower commands it needs, then `just check-all`
     once at the end) and report what passed, what it decided that the plan left open,
     and what is doubtful.
   The implementer does not commit.
2. Read its report. Every decision it took goes into the plan's decision log (one line
   with the reason).
3. **Reviewer subagent.** It gets the diff (`git diff`) and the plan file, never the
   implementer's report or conclusions. Ask for findings ranked critical, warning, nit,
   each with file, line and a concrete failure.
4. Go to review.md with the findings.
5. When the commit is clean: commit with the plan's subject (Conventional Commits, at
   most 72 characters). Review fixes for an earlier commit are
   `git commit --fixup=<sha>`.

After the last commit set `Status: review` once more for a final review over the whole
branch (`git diff main...HEAD`), then decisions.md.
