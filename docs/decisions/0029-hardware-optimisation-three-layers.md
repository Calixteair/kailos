---
id: ADR-0029
status: accepted
date: 2026-12-12
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0029 — Hardware optimisation in three layers

## Context and problem statement
Hardware optimisation needs a structure. The decision splits it into three layers.

## Decision outcome
Hardware optimisation has three layers: a safe core, detection at install time, and a `performance` module.

### Consequences
- The core carries only safe settings.
- Hardware-specific tuning is detected at install time or provided by the `performance` module.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-12.
