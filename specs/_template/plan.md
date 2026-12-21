---
spec: SPEC-NNNN
status: draft        # draft | approved (gate 2, maintainer only)
updated: YYYY-MM-DD
---

# Plan — SPEC-NNNN

<!-- Written after gate 1 (spec approved). Says HOW. Keep it short. -->

## Design
How it works: components, data flow, interfaces (CLI, IPC messages, file formats).
A diagram if it saves words; update `docs/architecture/` if a public diagram changes.

## Files touched
| Path | Change | Notes |
|---|---|---|
| `crates/…` | new | |

## Decisions to record
- New ADRs this plan needs (`docs/decisions/NNNN-title.md`), or "none".

## Risks
| Risk | Mitigation |
|---|---|
| … | … |

## Verification
<!-- One row per acceptance criterion; no criterion without a verification.
`just spec-check` enforces this table. -->
| Criterion | Kind | Verification |
|---|---|---|
| AC-1 | unit test | `crates/x/src/lib.rs::tests::name` |
| AC-2 | VM scenario | `kailos-lab run --answers lab/scenarios/name.toml` |
| AC-3 | bench | `kailos bench name` (budget: …) |
