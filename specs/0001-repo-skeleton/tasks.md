---
spec: SPEC-0001
updated: 2026-12-22
---

# Tasks — SPEC-0001

<!-- Batches with disjoint files: one agent per batch, batches of a wave run
in parallel. Every batch names the command that proves it is done. -->

| Batch | Wave | Files owned | Criteria | Verification | Status |
|---|---|---|---|---|---|
| B1 | 1 | `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `rustfmt.toml`, `deny.toml`, `crates/kailos/**`, `.gitignore`, `LICENSE-MIT`, `LICENSE-APACHE`, `CHANGELOG.md`, `README.md`, `core/README.md`, `modules/README.md`, `installer/README.md` | AC-1, AC-2, AC-3 | `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo deny check` | done |
| B2 | 1 | `docs/architecture/**` | AC-7 | `just mermaid`, `just links`, forbidden-strings grep | done |
| B3 | 1 | `justfile`, `tools/**`, `.githooks/**`, `.github/workflows/*.yml`, `.gitleaks.toml` | AC-4, AC-5, AC-6, AC-8, AC-9, AC-10 | `just ci-local` | done |
| B4 | 2 | `tests/**` | AC-1 to AC-10 (see plan) | `just test` | done |
| B5 | 2 | `docs/decisions/0001-*.md` to `0003-*.md`, `specs/0001-repo-skeleton/*` | — | `just links` | done |

Status: `todo` → `doing` → `done` (verified) or `blocked` (say why below).

Notes:
- `just ci-local` runs the eight checks of AC-4. `just mermaid` stays separate (Q-D: CI job on `docs/**`, local on demand), because the mermaid-cli image is large.
- Rust toolchain pinned to 1.100.1 (stable on 2026-12-22).

## Final checklist
- [x] Every criterion verified by its command (`/verify`); AC-6 and AC-8 in GitHub Actions on the PR
- [x] `just ci-local` passes (bats: 77 tests)
- [ ] `just spec-check` passes, traceability matrix regenerated (tool arrives with SPEC-0002: skipped for this spec)
- [x] Fresh-context review done (two passes), blocker and should-fix findings fixed; remaining nits listed in the PR
- [x] Docs, changelog and affected `docs/architecture/` diagrams updated
- [x] Spec status set to `implemented` after merge
