---
id: ADR-0027
status: accepted
date: 2026-12-12
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0027 — Python and TypeScript only in narrow cases

## Context and problem statement
Besides Rust and Bash, other languages may be needed. The decision bounds their use.

## Decision outcome
Python is allowed only in optional modules that require it; TypeScript only for the OpenCode plugin.

### Consequences
- Python appears only in optional modules that require it.
- TypeScript appears only in the OpenCode plugin.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-12.
