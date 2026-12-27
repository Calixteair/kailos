---
id: ADR-0039
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0039 — Cargo workspace with kailos, kailosd and per-module binaries

## Context and problem statement
The Rust code needs a structure that separates shared code from the programs shipped. The decision splits it into a workspace of crates and binaries.

## Decision outcome
Rust is split as a Cargo workspace with shared library crates and the binaries `kailos` (light CLI, hooks, watch), `kailosd` (desktop daemon) and `kailos-<module>` installed with their module (`kailos foo` runs `kailos-foo`, git-style).

### Consequences
- Shared code lives in library crates of one Cargo workspace.
- `kailos foo` runs `kailos-foo` when that module binary is installed, as git does.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
