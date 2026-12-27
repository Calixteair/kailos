---
id: ADR-0057
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0057 — Module creator path with kailos module commands

## Context and problem statement
People who write modules need a clear route from first draft to publication. The decision defines commands and publication targets.

## Decision outcome
Module creators get a path: `kailos module new / link / lint / test`, then a personal source, a public source or an official PR.

### Consequences
- `kailos module new / link / lint / test` cover the authoring workflow.
- Publication goes to a personal source, a public source or an official PR.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
