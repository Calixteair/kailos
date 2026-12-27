---
id: ADR-0075
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0075 — `phone` module on the KDE Connect protocol

## Context and problem statement
kailOS needs phone integration. This decision defines a `phone` module on the KDE Connect protocol with a default and an alternative.

## Decision outcome
A `phone` module uses the KDE Connect protocol, with `kdeconnectd` by default and Valent as an alternative (`kailos alt phone valent`); the default is re-evaluated with bench measurements. The interface is fully kailOS (swaync notifications, MPRIS music, widget) with no KDE UI; screen mirroring, push notifications, session resume over SSH and tmux, and file transfer are optional extras.

### Consequences
- `kdeconnectd` is the default and Valent an alternative through `kailos alt phone valent`.
- The default is re-evaluated with bench measurements, and the interface stays fully kailOS with no KDE UI.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
