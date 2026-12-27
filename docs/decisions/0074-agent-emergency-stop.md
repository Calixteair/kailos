---
id: ADR-0074
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0074 — Agent emergency stop

## Context and problem statement
Users need a way to halt agents at once. This decision defines an emergency stop and what it does.

## Decision outcome
An agent emergency stop (shortcut, bar button, `kailos agent stop --all`) stops all agents, locks the agents vault, revokes access and cuts the sandboxes' network.

### Consequences
- It is available as a shortcut, a bar button and `kailos agent stop --all`.
- It stops all agents, locks the agents vault, revokes access and cuts the sandboxes' network.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
