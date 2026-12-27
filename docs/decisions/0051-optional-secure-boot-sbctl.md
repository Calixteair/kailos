---
id: ADR-0051
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0051 — Optional Secure Boot through sbctl in P4

## Context and problem statement
Secure Boot support has to be scoped and scheduled. The decision makes it optional, in P4.

## Decision outcome
Secure Boot is optional through `sbctl`, in P4 (`kailos secureboot enable` plus a pacman signing hook).

### Consequences
- It is enabled with `kailos secureboot enable`.
- A pacman signing hook is part of it.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
