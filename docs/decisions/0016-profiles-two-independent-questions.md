---
id: ADR-0016
status: accepted
date: 2026-12-11
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0016 — Profiles are two independent questions

## Context and problem statement
The installer needs to know the user's setup. The decision defines what a profile is.

## Decision outcome
Profiles are two independent questions: is there a server, and is there an Android phone?

### Consequences
- The server question and the Android phone question are answered separately.
- Any combination of the two answers is valid.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-11.
