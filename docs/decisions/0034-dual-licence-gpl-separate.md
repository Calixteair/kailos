---
id: ADR-0034
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: [SPEC-0001]
scoping-migration: true
supersedes: null
---

# ADR-0034 — Dual MIT OR Apache-2.0 licence, GPL programs kept separate

## Context and problem statement
kailOS needs a licence for its core and modules, and some customised programs it relies on may be GPL. The decision states how both are handled.

## Decision outcome
kailOS is licensed MIT OR Apache-2.0 (dual, at the user's choice) for the core and the modules. A customised GPL program lives in its own fork or patch set under GPL and is installed as a separate program, never copied into kailOS code.

### Consequences
- The core and the modules can be reused under either licence, at the user's choice.
- A customised GPL program is packaged and installed as a separate program, not merged into kailOS code.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
