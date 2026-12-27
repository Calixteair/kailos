---
id: ADR-0031
status: accepted
date: 2026-12-12
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0031 — Overrides by load order, not copy plus backup

## Context and problem statement
Users customise their configuration. The decision sets how overrides work.

## Decision outcome
Overrides work by load order: defaults first, then user files that are never rewritten, rather than copy plus `.bak` (a lesson from Omarchy).

### Consequences
- Defaults load first, then user files.
- User files are never rewritten by kailOS.
- Copy plus `.bak` is not used.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-12.
