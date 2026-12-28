---
id: SPEC-0002
title: Spec-driven method tooling
status: implemented
tier: T2
author: calixteair
created: 2026-12-17
updated: 2026-12-22
adrs: [ADR-0005, ADR-0006, ADR-0007]
supersedes: null
superseded_by: null
---

# SPEC-0002 — Spec-driven method tooling

## Problem
The project's method (specs with EARS criteria, approval gates, ADRs, traceability) is only written down in `AGENTS.md`. Nothing enforces it: a criterion can lack a verification, code can land before its spec is approved, behaviour can drift from its spec, a principle can change silently. The method must be tooled before the first product code (lot 2), or the first lots will be built without its guarantees.

## For whom
- The maintainer: gates checked by CI and hooks, not by memory; one page of spec to review instead of a raw diff.
- AI agents and contributors: a public process guide, templates and skills that make the right path the easy one.

## Scope
- In: `kailos-spec`, a dev tool in the workspace, not shipped (`check`, `matrix`, `metrics`), run by `just spec-check` and CI.
- In: templates (`specs/_template/`, `docs/decisions/_template.md`), skills `/spec` … `/review`, PR template, `spec-approved` and `no-behaviour-change` label rules, agent hook.
- In: public process guide `docs/process/` (English); principles of `AGENTS.md` numbered `C-1…` with an amendment log.

## Out of scope
- Token and post-merge-defect metrics: a later spec (risk: method tooling delaying the first code).
- Publishing specs on the project site: P4.
- Migrating scoping decisions to ADRs: SPEC-0004.

## Acceptance criteria
- **AC-1** — IF a criterion has no verification row in its `plan.md`, THEN `kailos-spec check` SHALL fail and name the spec and criterion.
- **AC-2** — IF a test cites a criterion that does not exist, THEN `kailos-spec check` SHALL fail and name the test.
- **AC-3** — IF a test function (`#[test]`, bats `@test`) cites neither a criterion nor `internal` with a reason, THEN `kailos-spec check` SHALL fail and name the test.
- **AC-4** — WHEN `kailos-spec matrix` runs, THE matrix SHALL list `internal` tests separately, with their count per crate.
- **AC-5** — IF a spec header is invalid or its status unknown, THEN `kailos-spec check` SHALL fail with the file and line.
- **AC-6** — IF a criterion matches no EARS pattern, THEN `kailos-spec check` SHALL fail with the file and line.
- **AC-7** — IF an ADR is referenced by no spec and no other ADR, and is not marked as a scoping migration, THEN `kailos-spec check` SHALL report it as orphaned.
- **AC-8** — IF a pull request changes a file listed in an implemented spec's `plan.md` without changing that spec, and changes no other spec whose `plan.md` lists that file, and lacks the `no-behaviour-change` label set by the maintainer, THEN `kailos-spec check` SHALL fail and name the spec.
- **AC-9** — IF `AGENTS.md` changes a numbered principle without adding a row to its amendment log, THEN `kailos-spec check` SHALL fail.
- **AC-10** — WHEN a spec is created from `specs/_template/`, `kailos-spec check` SHALL accept it with status `draft`.
- **AC-11** — WHEN `kailos-spec matrix` runs, THE tool SHALL regenerate `docs/traceability.md` from specs and tests.
- **AC-12** — IF the committed `docs/traceability.md` differs from the regenerated one, THEN CI SHALL fail.
- **AC-13** — WHEN `kailos-spec metrics` runs, THE tool SHALL write `docs/process/metrics.md` with, per spec, its duration (first commit to merge) and its correction loops (reviews requesting changes plus failed CI runs), from git and GitHub pull request data only.
- **AC-14** — WHEN `just ci-local` or the stage 2 workflow runs, THE task runner SHALL run the recipe `just spec-check` and fail if it fails.
- **AC-15** — IF a pull request changes code under `core/`, `modules/`, `installer/` or `crates/` and its `Spec:` field names neither a spec nor `T0` / `T1`, THEN CI SHALL fail.
- **AC-16** — IF a pull request citing a T2 spec lacks the `spec-approved` label, or the label was added by someone other than the maintainer, THEN CI SHALL fail.
- **AC-17** — WHILE the current branch is named `<type>/NNNN-<slug>` and SPEC-NNNN is not `approved`, THE agent hook SHALL refuse edits outside `specs/` and `docs/` and say why.
- **AC-18** — WHERE the current branch name carries no spec number, THE agent hook SHALL allow edits.
- **AC-19** — THE repository SHALL provide the skills `/spec`, `/clarify`, `/plan`, `/tasks`, `/implement`, `/verify`, `/review` under `.claude/skills/`, and `AGENTS.md` SHALL describe them for other tools.
- **AC-20** — THE directory `docs/process/` SHALL describe the tiers, the circuit, the three gates and the spec lifecycle, and `AGENTS.md` SHALL link to it.

## Open questions
| # | Question | Answer |
|---|---|---|
| Q3 | ADR path: one file per ADR or a single `docs/decisions.md`? | One MADR file per ADR, `docs/decisions/NNNN-title.md`; the scoping texts that said `docs/decisions.md` are fixed (2026-12-17). |
| Q4 | How does the agent hook find the spec of a branch? | From the branch name (`feat/0007-kailos-watch` → SPEC-0007), locally, no network; branches without a number count as T0/T1 (2026-12-17). |
| Q5 | How to detect a behaviour change without a spec change? | Files listed in an implemented spec's `plan.md` changed without that spec, unless the maintainer sets `no-behaviour-change` (2026-12-17); refined on 2026-12-18: a newer spec listing the file also counts (AC-8). |
| Q6 | How much of `kailos-spec metrics` in lot 1? | Minimal: duration and correction loops from git / PR data; tokens and post-merge defects in a later spec (2026-12-17; the tooling must not delay the first code). |
| Q7 | Traceability granularity (AC-3): every test function cites a criterion, or every test module / file? | Every test function cites a criterion, or `internal` with a reason; `internal` tests are counted apart in the matrix (AC-4) (2026-12-18). |
| Q8 | 20 criteria and ~60 ADR files exceed the ~10-files rule: move the ADR migration to its own spec? | Yes: SPEC-0004 (2026-12-18). |
| Q9 | How are scoping decisions triaged public / private before migration (the list itself is private)? | Moved to SPEC-0004: private triage list validated line by line by the maintainer; mixed decisions get a generic public wording (2026-12-18). |

## References
- Scoping notes (not public; decisions in `docs/decisions/`): development method (ADR-0060), the risk of method tooling delaying the first code.
- Depends on: SPEC-0001 (workspace, `justfile`, CI).
