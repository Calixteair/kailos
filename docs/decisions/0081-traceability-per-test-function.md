---
id: ADR-0081
status: accepted
date: 2026-12-18
decision-makers: calixteair
specs: [SPEC-0002]
scoping-migration: true
supersedes: null
---

# ADR-0081 — Traceability per test function

## Context and problem statement
Criteria must be traceable to tests. This decision sets the granularity and one exception.

## Decision outcome
Traceability is per test function; an exception `verifies: internal` is justified and counted separately in the matrix.

### Consequences
- Each test function cites the criterion it verifies.
- `verifies: internal` is allowed when justified and is counted separately in the matrix.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-18.
