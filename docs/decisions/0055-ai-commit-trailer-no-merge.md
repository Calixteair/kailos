---
id: ADR-0055
status: superseded by ADR-0084
date: 2026-12-17
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0055 — AI commits carry a trailer, AI never merges or tags

## Context and problem statement
Work done with an AI needs traceability and human control. The decision sets trailer, review and merge rules.

## Decision outcome
Commits and PRs made with an AI carry a `Co-Authored-By` trailer and state what the human reviewed; the AI never merges, never pushes to `main` and never tags.

### Consequences
- Commits and PRs made with an AI carry a `Co-Authored-By` trailer and state what the human reviewed.
- The AI never merges, never pushes to `main` and never tags.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
