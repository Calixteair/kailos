---
id: ADR-0046
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0046 — Updates notified, installed on request

## Context and problem statement
kailOS needs an update policy. The decision makes installation an explicit user action.

## Decision outcome
Updates are notified and installed on request: `kailosd` checks daily and shows an icon and the changelog; nothing installs without the user.

### Consequences
- `kailosd` checks daily and shows an icon and the changelog.
- Nothing is installed without the user.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
