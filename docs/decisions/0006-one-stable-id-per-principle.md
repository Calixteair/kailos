---
id: ADR-0006
status: accepted
date: 2026-12-22
decision-makers: calixteair
specs: [SPEC-0002]
scoping-migration: false
supersedes: null
---

# ADR-0006 — One stable ID per principle of AGENTS.md

## Context and problem statement
The principles of `AGENTS.md` may only change through a dated amendment. A tool can enforce this only if it can tell which text is a principle. What gets an ID?

## Decision drivers
- An amendment names exactly what changed.
- References from specs, reviews and other files stay valid.

## Considered options
1. One ID per bullet (`C-1`, `C-2`…), never renumbered
2. One ID per section

## Decision outcome
Chosen option: **one ID per bullet**. IDs are never renumbered or reused; a new principle takes the next free number wherever it is placed.

### Consequences
- Good: `kailos-spec check` names the principle that changed.
- Bad: even a wording fix of a principle needs an amendment row.

### Confirmation
`kailos-spec check --base <rev>` fails when a `C-n` bullet changes and the amendment log gains no row; `tests/method/process.bats` checks that the IDs are unique.

## Pros and cons of the options
### Per bullet
- Good: precise.
- Bad: about fifty IDs in the file.

### Per section
- Good: lighter to read.
- Bad: "section 4 changed" says little about a security rule being removed.

## More information
Plan: `specs/0002-method-tooling/plan.md` (choice Q-C).
