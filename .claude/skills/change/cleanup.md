# Phase: cleanup (owner)

Goal: the branch says what is true now; the plan leaves the tree.

Set `Status: cleanup`.

1. **Comment pass.** A separate subagent goes over `git diff origin/main...HEAD` with the
   keep list: an external constraint with its link, an invariant the code cannot
   express, a keep-in-sync note. Everything else goes; when unsure, delete, or encode it
   as a type, an assert or a test. `///` docs: one summary sentence plus what callers
   need (`# Errors`, `# Panics`, one example); prose moves to the book and the doc links
   it. Then `just check-comments`.
2. **Decisions.** Write or extend records in `docs/decisions/` (MADR minimal: status
   with date, context, decision, consequences) from the plan's questions and decision
   log. A new record takes the number the orchestrator assigned. A revised decision gets
   its record updated, with the new date in the status line.
3. **Status-quo docs.** Update the book chapters (reference, how-to, "Coming from
   Maud"), ARCHITECTURE.md (code map, invariants), AGENTS.md if a command changed,
   ROADMAP.md if a piece is done.
4. **Delete the plan file** in the same commit
   (`docs: decisions and docs for <name>`).
5. **History.** Autosquash the fixups (the plan's included):
   `GIT_SEQUENCE_EDITOR=true git rebase -i --autosquash origin/main`. The plan commit
   stays as the first commit and the deletion as the last, so `git log --diff-filter=D`
   finds the plan later. Every commit builds; run `just check-all` on the result.
6. **Changelog.** release-plz writes `CHANGELOG.md` from the commits; check that the
   subjects read well as changelog lines (`feat`, `fix` become entries).
7. Push with `--force-with-lease` and return to the orchestrator: the commit list, the
   decision records written, what no reviewer saw, anything doubtful.
