---
id: ADR-0040
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: [SPEC-0005]
scoping-migration: true
supersedes: null
---

# ADR-0040 — kailos-lab written in Rust inside the workspace

## Context and problem statement
`kailos-lab` is the tool used to test kailOS. The decision fixes its language and its location.

## Decision outcome
`kailos-lab` is written in Rust, inside the workspace.

### Consequences
- `kailos-lab` is written in Rust and lives in the Cargo workspace.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
