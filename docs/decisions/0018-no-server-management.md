---
id: ADR-0018
status: accepted
date: 2026-12-11
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0018 — kailOS does not manage the user's server

## Context and problem statement
Some users run a server next to their PC. The scope of kailOS has to be stated.

## Decision outcome
kailOS does not manage the user's server: it covers the PC side and provides a documented `docker compose` example.

### Consequences
- kailOS covers the PC side only.
- A documented `docker compose` example is provided for the server side.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-11.
