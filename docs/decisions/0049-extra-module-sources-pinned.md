---
id: ADR-0049
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0049 — Extra module sources, pinned and confirmed once

## Context and problem statement
The main repository serves everyone. The decision allows extra sources under trust rules.

## Decision outcome
The main repository serves everyone, and extra module sources can be added with `kailos source add` (private ones possible through SSH or a token); trust is confirmed once, sources are pinned to a commit and use the same format as official modules.

### Consequences
- Sources are added with `kailos source add`, private ones through SSH or a token.
- Trust is confirmed once and the source is pinned to a commit.
- Sources use the same format as official modules.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
