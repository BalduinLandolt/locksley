# Phase: decisions

Goal: the user sees every decision the plan did not make, and can veto it.

Set `Status: decisions`.

1. Tidy the plan's "Decision log": one numbered line per decision, what was decided and
   why, grouped by commit. Include rejected review findings and accepted nits.
2. Mark the ones that change behaviour a template author sees (an error message, a
   rendered form, an accepted or rejected template).
3. **Stop.** Present the log to the user, the marked items first.
4. For each veto: implement the alternative (implement.md and review.md for that
   change), update the log line with "(vetoed, <date>)" and the new decision.
5. When the user accepts, go to cleanup.md.
