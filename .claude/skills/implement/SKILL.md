---
name: implement
description: Implement one batch of tasks.md inside its owned files, with tests that cite the criteria they verify. Use when the plan is approved (gate 2) and a batch is ready.
---

# /implement

1. Check that gate 2 passed: `plan.md` has `status: approved`. Otherwise stop and say what is missing.
2. One agent per batch. Touch only the files the batch owns; a needed change elsewhere goes in your report.
3. Write tests first or with the code. Cite each: `verifies: SPEC-NNNN/AC-n` or `verifies: internal — <reason>`.
4. Follow AGENTS.md: no unwrap outside tests, shellcheck clean, nothing run on the host that belongs in a VM.
5. Run the linter and the closest tests, then the batch's verification command.
6. Report: what changed per file, what was run and its result, what is left. Do not commit unless asked.

Guardrails: agents never merge, never set the `spec-approved` label, never push to `main`. Process guide: `docs/process/README.md`.
