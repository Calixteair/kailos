---
id: ADR-0037
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0037 — LUKS encryption recommended and checked by default

## Context and problem statement
Disk encryption is a choice made at install time. The decision sets a default and keeps the option to opt out.

## Decision outcome
LUKS encryption is recommended and checked by default; it can be unchecked with a warning.

### Consequences
- The installer proposes LUKS encryption with the option checked.
- Unchecking it is possible, with a warning.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
