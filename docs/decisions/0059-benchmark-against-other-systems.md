---
id: ADR-0059
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0059 — kailOS is benchmarked against other systems on the same hardware

## Context and problem statement
kailOS needs a way to compare itself with other systems. This decision defines the comparison set, how budgets are set and how figures are reproduced.

## Decision outcome
kailOS is benchmarked against other systems (a mainstream distribution, Omarchy, a lightweight Linux, CachyOS and Windows 11) on the same hardware. Budgets are relative and fixed only after a reference measurement (P1 lot 2); CI guards against regressions and the scripts are public, so every figure can be replayed.

### Consequences
- Budgets stay relative and are fixed only after a reference measurement.
- CI guards against regressions, and public scripts let anyone replay the figures.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
