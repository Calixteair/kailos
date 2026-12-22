---
name: plan
description: Write plan.md for an approved spec: design, files touched, ADRs, risks and one verification per criterion. Use only after the spec is approved, before any implementation.
---

# /plan

1. Check `spec.md` has status `approved`. If not, stop and say so.
2. Read the architecture notes and decisions; check facts against upstream docs, not memory.
3. Write `plan.md` from the template: design, files touched, decisions to record as ADRs, risks.
4. Add a Verification table with one row per criterion: the exact command or test that proves it.
5. List the choices to confirm, each with a recommended option and its alternative.
6. Keep the plan status `draft`; run `just spec-check`. Stop: the maintainer approves the plan (gate 2).

Guardrails: agents never merge, never set the `spec-approved` label, never push to `main`. Process guide: `docs/process/README.md`.
