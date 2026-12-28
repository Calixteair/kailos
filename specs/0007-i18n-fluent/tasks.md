---
spec: SPEC-0007
updated: 2026-12-28
---

# Tasks — SPEC-0007

<!-- Batches with disjoint files: one agent per batch, batches of a wave run
in parallel. Every batch names the command that proves it is done. -->

| Batch | Wave | Files owned | Criteria | Verification | Status |
|---|---|---|---|---|---|
| B1 | 1 | `crates/kailos/**` (src, tests, Cargo.toml), `Cargo.lock`, `locale/**`, `tests/i18n/**` | AC-2 to AC-8, AC-1 (launcher sync part) | `tools/dev/run.sh cargo test -p kailos && tools/dev/run.sh cargo clippy -p kailos --all-targets -- -D warnings && just deny` | done |
| B2 | 1 | `packaging/kailos/PKGBUILD`, `packaging/tests/kailos-msg.bats`, `docs/decisions/0089-*.md`, `docs/architecture/{overview,kailosd}.md`, `CHANGELOG.md` | AC-1, AC-2 (root case) | `just package-test` (container lane accepted) | done |
| B3 | 2 | `docs/traceability.md`, `specs/0007-i18n-fluent/*` | all (verification run) | `just ci-local && just package-test` | done |

Status: `todo` → `doing` → `done` (verified) or `blocked` (say why below).

- B2 depends on B1's binary for its bats test: B2 writes against the contract below and is verified after B1 lands in the same branch.

## Shared contract
- Sources `locale/{en,fr}/cli.ftl`; ids prefixed by the file stem.
- Installed to `/usr/share/kailos/locale/<lang>/*.ftl` by the PKGBUILD (`install -Dm644 -t ... locale/en/*.ftl`, same for `fr`).
- `kailos msg <id> [-a name=value]... [--lang xx]`; exit codes: 0 found, 2 usage, 3 refused as root, 4 id missing everywhere (id printed), 5 locale unreadable; full table in `plan.md`.
- Language order: `KAILOS_LANG`, first line of `/etc/kailos/lang`, `LC_ALL`, `LC_MESSAGES`, `LANG`; `fr*` → French, else English.
- Locale directory: `$XDG_DATA_HOME/kailos/locale` (default `~/.local/share`) when it holds `en/` and the effective uid is not 0, else `/usr/share/kailos/locale`.

## Final checklist
- [x] Every criterion verified by its command (`/verify`)
- [x] `just ci-local` passes
- [x] `just spec-check` passes, traceability matrix regenerated
- [x] Fresh-context review done (`/review`), findings fixed
- [x] Docs, changelog and affected `docs/architecture/` diagrams updated
- [ ] Spec status set to `implemented` after merge
