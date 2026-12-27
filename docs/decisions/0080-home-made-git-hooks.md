---
id: ADR-0080
status: accepted
date: 2026-12-18
decision-makers: calixteair
specs: [SPEC-0001]
scoping-migration: true
supersedes: null
---

# ADR-0080 — Home-made Bash git hooks

## Context and problem statement
The repository needs git hooks. This decision chooses home-made Bash hooks without a dependency.

## Decision outcome
Git hooks are home-made in Bash (`.githooks/`, enabled by `just hooks`), with no dependency, tested by shellcheck and bats.

### Consequences
- Hooks live in `.githooks/` and are enabled by `just hooks`.
- They are tested by shellcheck and bats.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-18.
