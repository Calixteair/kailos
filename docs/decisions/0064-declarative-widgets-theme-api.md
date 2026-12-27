---
id: ADR-0064
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0064 — Declarative widgets and a versioned theme API

## Context and problem statement
Themes and users need to build widgets without writing code. This decision defines declarative widgets over generic data sources and display primitives.

## Decision outcome
Declarative widgets: kailOS provides generic data sources and display primitives that a theme or the user assembles in TOML without code, with a live `kailos widget preview` and a versioned theme API.

### Consequences
- Widgets are assembled in TOML without code and previewed live with `kailos widget preview`.
- The theme API is versioned.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
