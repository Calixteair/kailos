---
name: tasks
description: Split an approved plan into batches with disjoint files, grouped in waves, each with its verification command. Use after the plan is approved and before implementing.
---

# /tasks

1. Check `plan.md` is approved. If not, stop and say so.
2. Write `tasks.md` from the template: one row per batch with files owned, criteria covered, verification command, status.
3. Make the file sets of all batches disjoint: one agent per file at a time.
4. Group batches in waves: batches of a wave run in parallel; a batch that needs another's output goes in a later wave.
5. Every batch names the command that proves it done.
6. Add the shared contract (interfaces, formats) the batches depend on. Run `just spec-check`.

Guardrails: agents never merge, never set the `spec-approved` label, never push to `main`. Process guide: `docs/process/README.md`.
