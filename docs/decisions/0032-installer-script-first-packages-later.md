---
id: ADR-0032
status: superseded by ADR-0062
date: 2026-12-12
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0032 — Installer script first, packages later

## Context and problem statement
kailOS can be delivered as an install script or as packages. The delivery form is staged over the project phases.

## Decision outcome
The installer is a script for P1-P3; packages (a meta-PKGBUILD) are considered later.

### Consequences
- Phases P1 to P3 use an installer script.
- Packages (a meta-PKGBUILD) are considered later.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-12.
