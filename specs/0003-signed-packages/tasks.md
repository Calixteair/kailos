---
spec: SPEC-0003
updated: 2026-12-22
---

# Tasks — SPEC-0003

<!-- Batches with disjoint files: one agent per batch, batches of a wave run
in parallel. Every batch names the command that proves it is done. -->

| Batch | Wave | Files owned | Criteria | Verification | Status |
|---|---|---|---|---|---|
| B1 | 1 | `packaging/**`, `installer/repo-setup.sh`, `installer/README.md`, `tools/pkg/build.sh`, `tools/pkg/test.sh`, `tools/dev/Containerfile`, `justfile`, `.gitignore`, `crates/kailos/tests/version.rs` | AC-1 to AC-5, AC-7, AC-8, AC-11, AC-12 | `just packages && just package-test` | done |
| B2 | 1 | `.github/workflows/packages.yml`, `.github/workflows/release.yml`, `tools/pkg/check-release-key.sh`, `tests/ci/workflows.bats`, `tests/ci/release-key.bats`, `docs/process/release-key.md` | AC-6, AC-9, AC-10 | `bats tests/ci/` | done |
| B3 | 2 | `CHANGELOG.md`, `docs/architecture/ci.md`, `docs/traceability.md`, `specs/0003-signed-packages/*` | — | `just ci-local` | done |
| B4 | 3 | `packaging/kailos-keyring/kailos.gpg`, `packaging/kailos-keyring/kailos-trusted` | AC-11 | `just package-test` | blocked |

Status: `todo` → `doing` → `done` (verified) or `blocked` (say why below).

- B4 is blocked until the maintainer creates the release key offline (`docs/process/release-key.md`).

Shared contract:
- `just packages` fills `out/repo/` (git-ignored): `kailos-<ver>-<rel>-x86_64.pkg.tar.zst`, `kailos-keyring-…-any.pkg.tar.zst`, `kailos-test-keyring-…-any.pkg.tar.zst`, one `.sig` each, `kailos.db`, `kailos.files` and their `.sig` (repository name `kailos`), `test-key.asc` (public).
- `tools/pkg/build.sh` modes: default (test key, everything above) and `--release` (packages `kailos` and `kailos-keyring` only, **unsigned**, no database, into `out/release/`; refuses when `packaging/kailos-keyring/kailos.gpg` is missing). `release.yml` signs in a separate job.
- Without `kailos.gpg`, the default mode builds `kailos-keyring` from a throwaway stand-in key and prints a warning; that package never leaves `out/`.
- `tools/pkg/check-release-key.sh` reads the keyring of `GNUPGHOME`; exit 0 when the key is acceptable, 1 with one line per reason otherwise.
- Release secret name: `RELEASE_SIGNING_SUBKEY` (armoured output of `gpg --export-secret-subkeys`), environment `release`, fixed release tag `repo`.

## Final checklist
- [x] Every criterion verified by its command (`/verify`), except AC-11 which waits for the release key (B4)
- [x] `just ci-local`, `just packages` and `just package-test` pass
- [x] `just spec-check` passes, traceability matrix regenerated
- [x] Fresh-context security review done (`/review`): no blocker, eight should-fix fixed
- [x] Docs, changelog and affected `docs/architecture/` diagrams updated
- [ ] Spec status set to `implemented` after merge and after the key ceremony (AC-11)
