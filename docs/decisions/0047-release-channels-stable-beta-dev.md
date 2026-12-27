---
id: ADR-0047
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0047 — Release channels stable, beta and dev

## Context and problem statement
kailOS needs release channels. The decision defines three channels and a command to manage them.

## Decision outcome
Release channels are stable (default), beta and dev (`main`), managed with `kailos channel`.

### Consequences
- Stable is the default channel; dev follows `main`.
- The channel is switched with `kailos channel`.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
