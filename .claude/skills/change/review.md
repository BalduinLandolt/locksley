# Phase: review (owner)

Goal: no critical findings left, without trusting either side blindly.

1. **Reviewer subagent.** It gets the diff (`git diff`, or `git diff origin/main...HEAD`
   for the final review) and the plan file, never your reasoning or an implementer's
   report. Ask for findings ranked critical, warning, nit, each with file, line and a
   concrete failure. Have it also read [0019](../../../docs/decisions/0019-complexity.md):
   a "yes" to one of its questions that the plan does not name anywhere is a warning.
   It writes its report to a file that you read (owner.md, "Subagents").
2. Check each finding against the code yourself (read the lines, run the case). A
   finding is real only if you can state the failing input or the broken rule.
3. Fix real criticals and warnings (yourself or through an implementer with the file,
   line and failure). Nits: fix them if cheap, else log them as accepted. For a missing
   "yes": simplify, or log it (fast path: name it when you return).
4. Rejected findings: one line each in the decision log with the reason.
5. Run a fresh reviewer on the new diff and the plan (not the previous review, not the
   fixes' reasoning).
6. Repeat until a reviewer reports no critical findings. After three rounds with new
   criticals each time, stop and report to the orchestrator: the design may be wrong.
