# Phase: discuss

Goal: agree with the user what the change is, before any plan is written.

1. Read the issue (`gh issue view <n>`), the ROADMAP entry it belongs to, and the
   decision records it touches (`docs/decisions/`).
2. Read the code it changes (ARCHITECTURE.md's code map says where). Note what exists,
   what the change adds, and which rules in `docs/decisions/` it extends or revises.
3. Tell the user in a few lines: the scope, what is out of scope, the open questions
   you already see, and a short kebab-case name for the plan (`value-checks`).
4. When the user agrees, create a branch `docs/<name>` and the plan file
   `docs/changes/<name>.md` with only:

   ```markdown
   # <Title>

   Status: discuss

   Issue: #<n>

   ## Decision log
   ```

5. Continue with plan.md.

If the change is small (a bug fix with an obvious fix, a typo), skip the plan: fix it on
a branch, run `just check-all`, and go to pr.md.
