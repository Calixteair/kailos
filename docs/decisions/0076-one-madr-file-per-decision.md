---
id: ADR-0076
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: [SPEC-0002]
scoping-migration: true
supersedes: null
---

# ADR-0076 — One MADR file per decision

## Context and problem statement
Architecture decisions need a recorded form. This decision sets the format and location of ADRs.

## Decision outcome
ADRs use one MADR file per decision, `docs/decisions/NNNN-title.md`.

### Consequences
- Each decision is its own MADR file in `docs/decisions/`, named `NNNN-title.md`.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
