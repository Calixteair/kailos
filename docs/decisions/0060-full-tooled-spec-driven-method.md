---
id: ADR-0060
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: [SPEC-0002]
scoping-migration: true
supersedes: null
---

# ADR-0060 — Full, tooled Spec-Driven Development from lot 1

## Context and problem statement
The project needs a development method for work done largely with AI. This decision selects a full, tool-enforced Spec-Driven Development process.

## Decision outcome
The method is full, tooled Spec-Driven Development: versioned constitution, `SPEC-NNNN` specs with statuses, EARS criteria, MADR ADRs in `docs/decisions/`, a generated traceability matrix, a blocking `just spec-check` in CI, tool-enforced gates, metrics and retrospectives, and a public write-up, all in place from lot 1 of P1.

### Consequences
- Specs, ADRs and the traceability matrix are versioned and generated or checked by tools.
- `just spec-check` blocks CI when the method is not followed.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
