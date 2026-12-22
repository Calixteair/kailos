---
name: clarify
description: List the ambiguities of a draft spec as questions with options and a recommendation, then record the maintainer's answers. Use before planning, whenever a spec has open questions or vague criteria.
---

# /clarify

1. Read `spec.md` and the ADRs in `docs/decisions/`. Find ambiguities, missing cases and untestable criteria.
2. Ask each as a question with 2 to 4 options and one recommendation with its reason. One question per point, none that the repository already answers.
3. Wait for the answers. Never guess one.
4. Record each answer with its date under Open questions, and update the criteria it changes.
5. Set status `clarified` once nothing is open, then run `just spec-check`.
6. Stop: the maintainer approves the spec (gate 1).

Guardrails: agents never merge, never set the `spec-approved` label, never push to `main`. Process guide: `docs/process/README.md`.
