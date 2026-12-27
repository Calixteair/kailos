---
id: ADR-0019
status: accepted
date: 2026-12-11
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0019 — One public monorepo, private modules elsewhere

## Context and problem statement
The core and the modules need a repository layout. Not every module is meant to be public.

## Decision outcome
kailOS is one public monorepo (core and public modules); private modules live in separate sources.

### Consequences
- Core and public modules live in one public repository.
- Private modules are kept in separate sources.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-11.
