---
id: ADR-0070
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0070 — `paru` as the official AUR helper

## Context and problem statement
kailOS needs one AUR helper. This decision designates `paru` and states what it shows.

## Decision outcome
`paru` is the official AUR helper; it shows PKGBUILDs and diffs, with an optional review by `module-reviewer`.

### Consequences
- PKGBUILDs and diffs are shown.
- An optional review by `module-reviewer` is available.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
