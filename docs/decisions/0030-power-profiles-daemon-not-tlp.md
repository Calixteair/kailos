---
id: ADR-0030
status: accepted
date: 2026-12-12
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0030 — power-profiles-daemon with amd-pstate-epp, not TLP

## Context and problem statement
Power management can be handled by `power-profiles-daemon` or by TLP, and the two conflict.

## Decision outcome
`power-profiles-daemon` with `amd-pstate-epp` is used, not TLP (they conflict).

### Consequences
- `power-profiles-daemon` is used with `amd-pstate-epp`.
- TLP is not installed alongside it.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-12.
