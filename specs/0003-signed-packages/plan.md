---
spec: SPEC-0003
status: approved     # draft | approved (gate 2, maintainer only)
updated: 2026-12-22
---

# Plan — SPEC-0003

## Design

### Layout
```
packaging/
  kailos/PKGBUILD                 # binary kailos + empty /usr/share/kailos, /etc/kailos
  kailos-keyring/PKGBUILD         # release primary public key for pacman-key
  kailos-keyring/kailos.gpg       # public key only (added by the maintainer, see "Release key")
  kailos-keyring/kailos-trusted   # fingerprint:4:
  kailos-keyring/kailos-revoked   # empty
  tests/*.bats                    # package tests, run inside the test container only
installer/repo-setup.sh           # adds the [kailos] repository (precursor of the installer step)
tools/pkg/build.sh                # builds packages + test repository in the build container
tools/pkg/test.sh                 # starts the throwaway test container and runs packaging/tests
.github/workflows/packages.yml    # stage 2: build + package tests, no secret
.github/workflows/release.yml     # stage 4: tag by a maintainer, only reader of the signing subkey
```

### Build (`just packages`, AC-1, AC-2, AC-12)
`tools/pkg/build.sh` runs in the `kailos-dev` image (which gains `base-devel` and an unprivileged `builder` user):
1. `git archive HEAD` gives the source tarball; `pkgver` comes from the workspace version.
2. A throwaway test key is generated in a temporary `GNUPGHOME` (ed25519, no passphrase, never written to the repository or the host home). It also produces a `kailos-test-keyring` package (same layout as `kailos-keyring`, test key only), built only for the test repository (AC-12).
3. `makepkg` runs as `builder` (non-root inside the rootless container, no `sudo` on the host), with `--sign` using the test key; `cargo fetch --locked` in `prepare()`, `cargo build --frozen --release -p kailos` in `build()`.
4. `repo-add --sign --verify` builds `kailos-test.db` signed with the test key. The output directory `out/repo/` (ignored by git) holds packages, signatures, database and the test public key.

`kailos-keyring` is built from the committed `kailos.gpg`. Until the maintainer has added that key, local builds use a throwaway stand-in with a warning (AC-1), and `release.yml` refuses to build.

`kailos-keyring` has an install script like `archlinux-keyring` (`pacman-key --populate kailos`), so an upgrade delivers new subkeys and revocations.

### Repository setup (`just repo-setup`, AC-3)
`installer/repo-setup.sh [--server URL]`, Bash, idempotent; the signature level is fixed, not an option:
- writes `/etc/pacman.d/kailos.conf` with `[kailos]`, `SigLevel = Required TrustedOnly` (a global `TrustAll` must not leak in), `Server = <URL>`;
- appends `Include = /etc/pacman.d/kailos.conf` to `/etc/pacman.conf` only if that exact line is absent; never edits anything else in `pacman.conf`;
- refuses when `[kailos]` is defined elsewhere, checks the effective configuration with `pacman-conf` and rolls back on any difference;
- `sudo` only for those two writes when not root (the installer path); in tests it runs as root inside the container.
Default server: GitHub Releases of the repository, fixed release tag `repo` (Q-D).

### Package tests (`just package-test`, AC-3…AC-5, AC-7, AC-8)
`tools/pkg/test.sh` starts a fresh `docker.io/library/archlinux` container (rootless podman, `--rm`, nothing on the host), mounts `out/repo/` read-only and `packaging/tests/` and `installer/`, installs `bats`, then runs `bats packaging/tests/` inside it as container root. The tests:
- init `pacman-key`, install `kailos-test-keyring`, populate it, run `repo-setup.sh --server file:///repo` twice: exactly one `Include` line, `SigLevel = Required` (AC-3);
- `pacman -Sy kailos kailos-test-keyring`: files listed by `pacman -Ql` stay under `/usr/bin`, `/usr/share/kailos`, `/etc/kailos`, `/usr/share/pacman/keyrings` (AC-4); `kailos --version` prints `kailos <version>` (AC-8);
- copies of the repository with an unsigned package, a tampered database signature, and a package signed by an unknown key: pacman refuses each (AC-5).
Each test file refuses to run outside that container: marker variable and `/run/.containerenv` (AC-7). These tests are not in `just ci-local` (slow, Q-C); `packages.yml` runs `just packages` and `just package-test` on pull requests that touch `packaging/`, `crates/kailos/`, `installer/`, `tools/pkg/` or the workflow.

### Release key (AC-6, AC-9, AC-10, AC-11; ADR-0004)
- The maintainer creates, offline, an ed25519 **certify-only primary key** and a **signing-only subkey expiring within one year**, plus a revocation certificate, following `docs/process/release-key.md` (public procedure, no secret in it).
- Only the subkey's secret part (`gpg --export-secret-subkeys`) goes into the GitHub environment `release`, which requires the maintainer's approval and accepts only protected `v*` tags. The primary secret key never leaves offline media (AC-10).
- `packaging/kailos-keyring/kailos.gpg` holds the primary **public** key; `kailos-trusted` holds its fingerprint (AC-11).
- `release.yml`: `on: push: tags: ['v*']`, job `environment: release`, permissions `contents: write` (upload release assets) — the only workflow with `secrets.` and the only one with a write scope. Before signing, it fails if the imported secret key has a usable primary secret (`gpg --list-secret-keys --with-colons` must show the primary as a stub) or if the subkey expires more than one year after its creation (AC-9, AC-10). The packages are built in a first job without the key, so no build script or dependency can read it; a second job, the only one in the `release` environment, signs them and the `kailos.db` with the subkey and uploads them to the `repo` release.
- `tests/ci/workflows.bats` is amended: `secrets.` and `write` scopes allowed only in `release.yml`, which must trigger on tags only and use `environment: release` (AC-6).

## Files touched
| Path | Change | Notes |
|---|---|---|
| `packaging/kailos/PKGBUILD` | new | |
| `packaging/kailos-keyring/{PKGBUILD,keyring.install,kailos-trusted,kailos-revoked}` | new | |
| `packaging/kailos-keyring/kailos.gpg` | new | public key, added by the maintainer after the offline key ceremony |
| `packaging/tests/*.bats` | new | run only inside the test container |
| `installer/repo-setup.sh`, `installer/README.md` | new, edit | |
| `tools/pkg/build.sh`, `tools/pkg/test.sh`, `tools/pkg/check-release-key.sh`, `tools/pkg/publish.sh` | new | `publish.sh`: signing and upload steps of `release.yml`, testable with throwaway keys |
| `tools/dev/Containerfile` | edit | `base-devel`, `builder` user |
| `justfile` | edit | `packages`, `package-test`, `repo-setup` |
| `.github/workflows/packages.yml`, `.github/workflows/release.yml` | new | |
| `tests/ci/workflows.bats`, `tests/ci/release-key.bats`, `tests/ci/publish.bats` | edit, new | AC-6; AC-9 and AC-10 on throwaway keys |
| `crates/kailos/tests/version.rs` | edit | cite `SPEC-0003/AC-8` instead of `internal` |
| `docs/process/release-key.md` | new | key ceremony, rotation, revocation |
| `docs/decisions/0004-release-signing-key-model.md` | new | written with this plan (spec Q11) |
| `.gitignore`, `CHANGELOG.md`, `docs/architecture/ci.md` | edit | `out/`; changelog; stage 4 details if needed |

## Decisions to record
- ADR-0004: release signing key model (written with this plan).
- No other ADR: the choices below are local to this spec.

## Risks
| Risk | Mitigation |
|---|---|
| The maintainer's offline key ceremony delays the merge | everything except `kailos.gpg` and AC-11 is testable with throwaway keys; the ceremony is the last task, with a step-by-step procedure |
| `makepkg` under rootless podman: `fakeroot` or file ownership issues | build in a container-internal directory as `builder`, copy results out as container root (host user) |
| Fixed `repo` release tag replaced on each release: a client may fetch a half-uploaded set | upload the database last; packages keep versioned file names |
| Repository moves to an organisation later | GitHub redirects release URLs after a transfer; `repo-setup.sh --server` allows an override |
| Package tests slow down every PR | separate workflow, path-filtered; not in `just ci-local` |
| Expired subkey blocks a release | `check-release-key.sh` warns 30 days before expiry; rotation procedure in `release-key.md` |

## Verification
| Criterion | Kind | Verification |
|---|---|---|
| AC-1 | command + bats | `just packages` exits 0 in `packages.yml`; `packaging/tests/build.bats` — both packages present, `makepkg` run as `builder` without `sudo` (`makepkg` itself refuses root) |
| AC-2 | bats | `packaging/tests/signatures.bats` — `gpg --verify` of the database and every package against the test key only; the release fingerprint is never among the signers |
| AC-3 | bats | `packaging/tests/repo-setup.bats` — run twice, one `Include` line, included file has `SigLevel = Required` |
| AC-4 | bats | `packaging/tests/install.bats` — `pacman -Ql` paths within the four allowed trees |
| AC-5 | bats | `packaging/tests/refuse.bats` — unsigned package, tampered database signature, unknown signer: each install fails |
| AC-6 | bats | `tests/ci/workflows.bats` — `secrets.` and write scopes only in `release.yml`, tag trigger, `environment: release` |
| AC-7 | bats | `packaging/tests/host-guard.bats` — `tools/pkg/test.sh` path never runs pacman outside a container; `tests/ci/workflows.bats` — package tests only in container steps |
| AC-8 | integration test + bats | `crates/kailos/tests/version.rs`; `packaging/tests/install.bats` — installed `kailos --version` output |
| AC-9 | bats | `tests/ci/release-key.bats` — `check-release-key.sh` accepts a signing subkey expiring in ≤ 1 year, refuses 2 years and a non-signing subkey |
| AC-10 | bats | `tests/ci/release-key.bats` — `check-release-key.sh` refuses a key whose primary secret is present |
| AC-11 | bats | `packaging/tests/keyring.bats` — `kailos.gpg` primary fingerprint equals `kailos-trusted` and certifies the signing subkey |
| AC-12 | bats | `packaging/tests/signatures.bats` — test key only in `kailos-test-keyring`; `kailos-keyring` contains no test key |

## Choices to confirm at gate 2
Recommended options are written into the design above; merging this plan confirms them.

| # | Choice | Recommended | Alternative |
|---|---|---|---|
| Q-A | Where packaging lives | top-level `packaging/` (PKGBUILDs, keyring, package tests) | `pkg/` or inside `installer/` |
| Q-B | Build image | `kailos-dev` + `base-devel` + `builder` user (one image to maintain) | a separate `kailos-pkg` image |
| Q-C | Package tests in `just ci-local` | no: `just package-test` on demand + path-filtered `packages.yml` | yes (adds a few minutes to every local run) |
| Q-D | Repository URL | GitHub Releases of this repository, fixed tag `repo` | one release per version (pacman needs a stable `Server` URL) |
| Q-E | Key algorithm | ed25519 primary and subkey | RSA 4096 (larger signatures, wider legacy support) |
