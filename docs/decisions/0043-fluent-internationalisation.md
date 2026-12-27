---
id: ADR-0043
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0043 — Internationalisation with Fluent

## Context and problem statement
User-facing text must be translatable from both Rust and Bash code. The decision picks one format for both.

## Decision outcome
Internationalisation uses Fluent (`.ftl`), one source for Rust and Bash.

### Consequences
- Translations live in Fluent `.ftl` files.
- Rust and Bash share the same single source.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
