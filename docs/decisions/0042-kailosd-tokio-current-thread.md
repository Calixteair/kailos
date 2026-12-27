---
id: ADR-0042
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0042 — kailosd on tokio current_thread

## Context and problem statement
`kailosd` is the desktop daemon and needs an async runtime. The decision names tokio `current_thread` and states the expected idle behaviour.

## Decision outcome
`kailosd` runs on tokio `current_thread`, chosen for its ecosystem (zbus, udev, hyprland-rs, the MCP SDK `rmcp`), shared with `kailos-mcp`. Idle wake-ups are expected to be near zero, as with the other options considered; the figure is confirmed with `kailos bench`.

### Consequences
- The runtime is shared with `kailos-mcp` and its ecosystem (zbus, udev, hyprland-rs, `rmcp`).
- The idle wake-up figure is to be confirmed with `kailos bench`.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
