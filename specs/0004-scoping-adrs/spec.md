---
id: SPEC-0004
title: Migrate scoping decisions to ADRs
status: implemented
tier: T2
author: calixteair
created: 2026-12-18
updated: 2026-12-22
adrs: []
supersedes: null
superseded_by: null
---

# SPEC-0004 — Migrate scoping decisions to ADRs

## Problem
About eighty decisions were taken during scoping and live in an internal log that leaves the public repository in lot 1. Without them, contributors and agents cannot see why kailOS is built the way it is, and `AGENTS.md` points to an empty `docs/decisions/`. Some decisions are personal or mix public architecture with private infrastructure, so they cannot be copied as they are.

## For whom
- Contributors and AI agents: every public decision, with its date and reason, in one standard format.
- The maintainer: nothing private published, nothing useful lost.

## Scope
- In: a private triage list classifying every scoping decision as public, generic (public part reworded) or private.
- In: one MADR ADR per public or generic decision, superseded decisions included and linked.

## Out of scope
- New decisions: they are written as ADRs directly, through the normal method.
- The triage list itself: it stays private, with the scoping notes.

## Acceptance criteria
- **AC-1** — THE private triage list SHALL classify every closed and superseded scoping decision as `public`, `generic` or `private`, each row approved by the maintainer.
- **AC-2** — THE directory `docs/decisions/` SHALL hold exactly one ADR per decision classified `public` or `generic`.
- **AC-3** — THE migrated ADRs SHALL carry `scoping-migration: true` and the original decision date, and SHALL pass `just spec-check`.
- **AC-4** — WHERE a decision is classified `generic`, THE ADR SHALL contain only the generic wording approved in the triage list.
- **AC-5** — IF a scoping decision was superseded, THEN its ADR SHALL have status `superseded by ADR-NNNN` and the replacing ADR SHALL name it in `supersedes`.
- **AC-6** — THE migrated ADRs SHALL contain no entry of the forbidden-strings list (SPEC-0001, AC-9).
- **AC-7** — WHEN the migration is merged, THE scoping decision log SHALL state that it is frozen and point to `docs/decisions/`.

## Open questions
| # | Question | Answer |
|---|---|---|
| Q1 | Triage method? | Private list prepared by the agent, validated line by line by the maintainer; mixed decisions get a generic public wording (2026-12-18, from SPEC-0002 Q9). |

## References
- Source: the private scoping decision log and its private triage list.
- Depends on: SPEC-0001 (pre-push check), SPEC-0002 (`just spec-check`, ADR rules).
