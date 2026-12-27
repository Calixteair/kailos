---
id: ADR-0073
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0073 — Secret unlocking for agents depends on the sandbox profile

## Context and problem statement
Coding agents sometimes need secrets. This decision defines how `kailos secret` unlocks them and what each profile allows, and excludes kailOS's own AI features.

## Decision outcome
For coding agents (Claude Code, OpenCode), not for kailOS's own AI features: `kailos secret` unlocks (key sealed in the session keyring or TPM) and the agent only receives authorised secrets: Cautious never alone, Balanced with the user's approval (notification or fingerprint), Autonomous and Free alone and journalled.

### Consequences
- The agent only receives authorised secrets.
- Cautious never unlocks alone, Balanced needs the user's approval, and Autonomous and Free act alone and journalled.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
