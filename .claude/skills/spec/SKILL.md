---
name: spec
description: Write the one-page spec of a T2 change (feature or module) from an idea or issue, with EARS acceptance criteria and open questions. Use when starting a new feature, module or behaviour change that needs a spec.
---

# /spec

1. Run `just spec-new <slug>`; it creates `specs/NNNN-<slug>/` from the template with status `draft`.
2. Fill `spec.md` on one page: problem, for whom, scope, out of scope. Say what and why, never how.
3. Write numbered acceptance criteria (`AC-1`…) in EARS wording, one behaviour each, each checkable by a command.
4. List every doubt under Open questions. Never invent an answer or a decision.
5. Keep status `draft`. If the spec grows past a page or about 8 files, propose a split.
6. Run `just spec-check` and fix findings. Then stop: gate 1 (approval) belongs to the maintainer.

Guardrails: agents never merge, never set the `spec-approved` label, never push to `main`. Process guide: `docs/process/README.md`.
