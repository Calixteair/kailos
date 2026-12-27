---
id: ADR-0079
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: [SPEC-0003]
scoping-migration: true
supersedes: null
---

# ADR-0079 — Package tests in a disposable rootless container

## Context and problem statement
Package tests must not run on the developer's host. This decision defines where they run before and after `kailos-lab` exists.

## Decision outcome
Package tests run in a disposable rootless container until `kailos-lab` exists, then move into the VM in lot 2; never on the host.

### Consequences
- Tests run in a disposable rootless container until `kailos-lab` exists, then in the VM in lot 2.
- Package tests never run on the host.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
