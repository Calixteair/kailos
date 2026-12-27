---
id: ADR-0054
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: [SPEC-0002]
scoping-migration: true
supersedes: null
---

# ADR-0054 — AI rules in AGENTS.md, CLAUDE.md and CLAUDE.local.md

## Context and problem statement
AI tools working on the project need shared rules, and some context is private. The decision splits them across three files.

## Decision outcome
AI rules live in `AGENTS.md` (common rules for all AI tools, in English), a `CLAUDE.md` that imports it, and a `CLAUDE.local.md` for private context kept out of git.

### Consequences
- `AGENTS.md` holds the common rules for all AI tools, in English.
- `CLAUDE.md` imports it, and `CLAUDE.local.md` holds private context kept out of git.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
