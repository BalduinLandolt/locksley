# Phase: decisions (orchestrator)

Goal: the user sees every decision the plan's text did not fix, and can veto it.

The owner returns with `Status: decisions` and the tidied decision log.

1. **Stop.** Present the log to the user, the items marked as visible to template
   authors first, then the rest grouped by commit. Do not re-verify them.
2. For each veto: send it to the owner (SendMessage resumes it with its context). It
   implements the alternative, reviews it and returns again; present the changed lines.
3. When the user accepts, tell the owner "accepted": it continues with cleanup.md and
   returns when the cleaned-up branch is pushed. Then pr.md.
