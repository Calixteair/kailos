---
id: ADR-0065
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0065 — Message packs driven by rules

## Context and problem statement
kailOS can show messages in several places of the desktop. This decision defines message packs and how they are produced and displayed.

## Decision outcome
Message packs provide theme lines, quotes, humour and contextual messages driven by rules over the agent session's data. They are shown on the lock screen, the bar, an empty workspace or the welcome screen, with an adjustable frequency; generation by the local model is optional and the sarcastic tone is off by default.

### Consequences
- Messages appear on the lock screen, the bar, an empty workspace or the welcome screen, at an adjustable frequency.
- Generation by the local model is optional and the sarcastic tone is off by default.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
