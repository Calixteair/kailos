---
id: ADR-0017
status: accepted
date: 2026-12-11
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0017 — Tailscale by default, Headscale in expert mode

## Context and problem statement
kailOS can connect the user's machines through a mesh VPN. A default must be chosen, with an alternative in expert mode.

## Decision outcome
Tailscale is the default mesh VPN and Headscale is available in expert mode (same client, switch without reinstalling).

### Consequences
- Tailscale is the default mesh VPN.
- Headscale is available in expert mode and uses the same client, so switching needs no reinstall.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-11.
