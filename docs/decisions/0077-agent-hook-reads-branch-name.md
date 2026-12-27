---
id: ADR-0077
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: [SPEC-0002]
scoping-migration: true
supersedes: null
---

# ADR-0077 — Agent hook reads the spec from the branch name

## Context and problem statement
The agent hook must know which spec applies. This decision derives it from the branch name.

## Decision outcome
The agent hook reads the spec from the branch name (`feat/0007-…` means `SPEC-0007`); a branch without number is T0/T1 and not blocked.

### Consequences
- `feat/0007-…` means `SPEC-0007`.
- A branch without a number is T0/T1 and is not blocked.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
