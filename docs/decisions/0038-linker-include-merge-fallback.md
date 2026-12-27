---
id: ADR-0038
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0038 — Linker works by include, generated merge as fallback

## Context and problem statement
kailOS provides default configuration while users keep their own files. The decision defines how the two are combined per application.

## Decision outcome
The linker works by include: `~/.config/<app>` sources the kailOS defaults, then the user file; a generated merge is used for applications without include.

### Consequences
- Applications with an include mechanism source the kailOS defaults first, then the user file.
- Applications without include get a generated merge.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
