---
id: ADR-0021
status: accepted
date: 2026-12-11
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0021 — btrfs with snapper is mandatory

## Context and problem statement
kailOS needs a file system and a snapshot tool. The decision makes one pair mandatory.

## Decision outcome
btrfs with snapper is mandatory.

### Consequences
- Every kailOS system uses btrfs.
- Snapper snapshots are available on every kailOS system.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-11.
