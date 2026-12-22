---
name: verify
description: Run the verification of every acceptance criterion from the plan and report a table of criterion, command and result. Use after implementation, before review and the pull request.
---

# /verify

1. List the criteria of `spec.md` and their verification in `plan.md`.
2. Run each verification command. Run `just spec-check` and `just ci-local`.
3. Report a table: criterion, command, result (pass, fail, not run) with the key output line.
4. Never claim a check you did not run. A criterion without verification, or one that cannot run here, is reported as such.
5. Do not edit code to make a check pass; report failures and stop.
6. Put the table in the pull request description.

Guardrails: agents never merge, never set the `spec-approved` label, never push to `main`. Process guide: `docs/process/README.md`.
