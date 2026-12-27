---
id: ADR-0083
status: accepted
date: 2026-12-21
decision-makers: calixteair
specs: [SPEC-0003]
scoping-migration: true
supersedes: null
---

# ADR-0083 — Machine-readable output is not translated

## Context and problem statement
`AGENTS.md` required every user-facing string to go through Fluent. This decision amends section 8 for machine-readable outputs.

## Decision outcome
`AGENTS.md` section 8 is amended: machine-readable outputs (`--json`, `--version` reduced to name and number) are not translated through Fluent, since they are not sentences.

### Consequences
- `--json` output and a `--version` reduced to name and number are not translated.
- The amendment is recorded in the `AGENTS.md` amendment log.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-21.
