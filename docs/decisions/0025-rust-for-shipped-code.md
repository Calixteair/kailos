---
id: ADR-0025
status: accepted
date: 2026-12-12
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: ADR-0033
---

# ADR-0025 — Rust for everything that ships

## Context and problem statement
kailOS ships a daemon, a command-line tool, hooks, an MCP server, themes and menus. The decision picks their language.

## Decision outcome
Rust is used for everything that ships (`kailosd`, CLI, hooks, MCP, themes, menus).

### Consequences
- The daemon, CLI, hooks, MCP, themes and menus are written in Rust.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-12.
