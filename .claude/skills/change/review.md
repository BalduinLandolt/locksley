# Phase: review

Goal: no critical findings left, without trusting either side blindly.

Set `Status: review`.

1. For each finding, check it against the code yourself (read the lines, run the case).
   A finding is real only if you can state the failing input or the broken rule.
2. Real critical findings and warnings: send them to an implementer subagent (foreground)
   with the file, line and the failure; it fixes them and runs the relevant tests.
   Nits: fix them if cheap, else list them in the decision log as accepted.
3. Rejected findings: one line each in the decision log with the reason.
4. Run a fresh reviewer subagent on the new diff and the plan (not the previous review,
   not the fixes' reasoning).
5. Repeat until the reviewer reports no critical findings. After three rounds with new
   criticals each time, stop and tell the user: the design may be wrong.

Then go back to implement.md for the next commit, or, after the final review over the
whole branch, to decisions.md.
