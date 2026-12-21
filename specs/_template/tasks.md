---
spec: SPEC-NNNN
updated: YYYY-MM-DD
---

# Tasks — SPEC-NNNN

<!-- Batches with disjoint files: one agent per batch, batches of a wave run
in parallel. Every batch names the command that proves it is done. -->

| Batch | Wave | Files owned | Criteria | Verification | Status |
|---|---|---|---|---|---|
| B1 | 1 | `crates/…` | AC-1 | `cargo test -p …` | todo |
| B2 | 1 | `installer/…` | AC-2 | `bats installer/tests/…` | todo |

Status: `todo` → `doing` → `done` (verified) or `blocked` (say why below).

## Final checklist
- [ ] Every criterion verified by its command (`/verify`)
- [ ] `just ci-local` passes
- [ ] `just spec-check` passes, traceability matrix regenerated
- [ ] Fresh-context review done (`/review`), findings fixed
- [ ] Docs, changelog and affected `docs/architecture/` diagrams updated
- [ ] Spec status set to `implemented` after merge
