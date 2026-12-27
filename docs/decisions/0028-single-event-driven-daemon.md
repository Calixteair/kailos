---
id: ADR-0028
status: accepted
date: 2026-12-12
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0028 — Single event-driven daemon, no polling

## Context and problem statement
kailOS needs a desktop daemon design. The decision makes it a single event-driven daemon.

## Decision outcome
kailOS has a single event-driven daemon, `kailosd`, which reacts to events (first the Hyprland IPC socket) and does not poll. A previous configuration was measured at about 210 wake-ups per minute at idle; that figure is context, not a kailOS promise. The kailOS target is set and checked with `kailos bench`.

### Consequences
- `kailosd` is the only desktop daemon and reacts to events instead of polling.
- The idle wake-up target is set and checked with `kailos bench`.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-12.
