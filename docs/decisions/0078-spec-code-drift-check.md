---
id: ADR-0078
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: [SPEC-0002]
scoping-migration: true
supersedes: null
---

# ADR-0078 — Spec and code drift check with a label exception

## Context and problem statement
Specs must stay aligned with the code. This decision makes `spec-check` detect drift and defines the exception.

## Decision outcome
`spec-check` fails if a PR touches a file of the `plan.md` of an implemented spec without touching the spec, unless the maintainer sets the `no-behaviour-change` label.

### Consequences
- A PR touching a file of an implemented spec's `plan.md` must touch the spec.
- The maintainer can bypass this with the `no-behaviour-change` label.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
