---
id: ADR-0066
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0066 — Generic `media` module through MPRIS

## Context and problem statement
kailOS needs media control. The decision defines a generic `media` module built on MPRIS.

## Decision outcome
A generic `media` module works through MPRIS (any player, and the phone through KDE Connect) and provides a widget, media keys, cover art and a music theme. Players are the user's choice. A generic `media` MCP is provided, with per-service MCPs where needed.

### Consequences
- Any MPRIS player works, and the phone through KDE Connect; players are the user's choice.
- A generic `media` MCP is provided, with per-service MCPs where needed.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
