---
id: ADR-0056
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0056 — Versioned and documented module API

## Context and problem statement
Modules rely on hooks and conventions that must stay stable. The decision versions and documents the module API.

## Decision outcome
The module API is versioned (`module-api = 1`) and publicly documented: hooks for configs, theme, `kailos-<name>` commands, binds, events, services, bar and launcher, MCP and skills, secrets, settings and health. It breaks only in a major version with a migration; names are per source (`kailos/x`), and a conflict is refused before any action.

### Consequences
- The API is versioned (`module-api = 1`) and publicly documented.
- It breaks only in a major version, with a migration.
- Names are per source (`kailos/x`), and a conflict is refused before any action.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
