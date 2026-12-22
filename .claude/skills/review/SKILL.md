---
name: review
description: Review a change in a fresh context, from the spec, plan and diff only, and report findings with severity, location, scenario and fix. Use after verify, before asking the maintainer to merge.
---

# /review

1. Start from a clean context. Read only `spec.md`, `plan.md` and the diff; ignore the implementation chat.
2. Check each criterion is met by the diff, that tests cite their criteria, and that AGENTS.md rules hold (security, licences, no user files written).
3. Report findings as: severity (blocker, major, minor), `file:line`, the scenario that breaks, the fix.
4. Say plainly when you found nothing, and list what you checked.
5. Do not edit code. The maintainer decides on the findings (gate 3).

Guardrails: agents never merge, never set the `spec-approved` label, never push to `main`. Process guide: `docs/process/README.md`.
