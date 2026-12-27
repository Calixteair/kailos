---
id: ADR-0026
status: accepted
date: 2026-12-12
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0026 — Bash and gum for installer and module scripts

## Context and problem statement
The installer and module scripts need a language. Writing a module must not require Rust.

## Decision outcome
Bash and gum are used for the installer and module scripts, so a module never requires Rust.

### Consequences
- The installer and module scripts are written in Bash with gum.
- A module never requires Rust.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-12.
