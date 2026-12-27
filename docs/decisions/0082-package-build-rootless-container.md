---
id: ADR-0082
status: accepted
date: 2026-12-18
decision-makers: calixteair
specs: [SPEC-0003]
scoping-migration: true
supersedes: null
---

# ADR-0082 — Package build in a disposable rootless container

## Context and problem statement
Packages must be built without touching the host. This decision defines the build environment.

## Decision outcome
Packages are built in a disposable rootless container (podman, non-root `makepkg`), with no `sudo` on the host.

### Consequences
- Builds use podman and a non-root `makepkg`.
- No `sudo` is needed on the host.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-18.
