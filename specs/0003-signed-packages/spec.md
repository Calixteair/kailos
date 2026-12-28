---
id: SPEC-0003
title: Signed pacman packages and test repository
status: implemented
tier: T2
author: calixteair
created: 2026-12-17
updated: 2026-12-28
adrs: [ADR-0004, ADR-0087]
supersedes: null
superseded_by: null
---

# SPEC-0003 — Signed pacman packages and test repository

## Problem
kailOS ships as signed pacman packages from P1 (`/usr/bin`, `/usr/share/kailos`, `/etc/kailos`), served from a signed `[kailos]` repository on GitHub Releases. None of that pipeline exists. It must be proven end to end, from build to signature check, before lots 3 to 5 put real content into the packages.

## For whom
- Users: one update path (`pacman -Syu`), every file tracked by pacman, nothing unsigned accepted.
- The maintainer: a signing key that only the release stage can use.
- Lots 3 to 5, which add content and packages to this pipeline.

## Scope
- In: PKGBUILDs for `kailos` (minimal binary that only prints its version, empty `/usr/share/kailos` and `/etc/kailos`) and `kailos-keyring`; a local test repository signed with a throwaway test key; GPG signing of releases restricted to CI stage 4.
- In: the release key model (offline primary key, signing-only subkey in CI), recorded as an ADR.
- In: a repository setup step (`just repo-setup`), precursor of the installer step that adds the `[kailos]` repository.
- In: package builds and checks in a disposable rootless container (podman); package tests move to `kailos-lab` once it exists.

## Out of scope
- `kailosd` and module packages: added by the lot that creates them.
- `[kailos-testing]` channel and `kailos channel`: P2.
- Reproducible-build verification (clean devtools chroot): later spec.
- Any `kailos` output other than `--version`: lot 3, with Fluent.
- Moving the package tests to `kailos-lab`: criterion of the lot 2 spec.

## Acceptance criteria
- **AC-1** — WHEN `just packages` runs, THE build SHALL produce `kailos` and `kailos-keyring` with `makepkg` run as a non-root user in a disposable rootless container, with no `sudo` on the host, and add them to the local test repository.
- **AC-2** — THE local test repository database and every package in it SHALL be signed with the test key, never with the release key.
- **AC-3** — WHEN `just repo-setup` runs in the test container, `pacman.conf` SHALL gain exactly one `Include` line, and the included file SHALL declare the repository with `SigLevel = Required`.
- **AC-4** — WHEN the packages are installed in the test container, THE files SHALL land only under `/usr/bin`, `/usr/share/kailos`, `/etc/kailos` and `/usr/share/pacman/keyrings`, or, for files named `kailos*`, in a directory read by a system mechanism (`/usr/lib/systemd/`, `/etc/systemd/system/*.d/`, `/etc/profile.d/`, `/usr/share/wayland-sessions/`) (amended 2026-12-28, ADR-0087).
- **AC-5** — IF a package or the repository database is unsigned or wrongly signed, THEN pacman SHALL refuse it in the container test.
- **AC-6** — THE release workflow (stage 4, triggered by a maintainer tag) SHALL be the only workflow that can read the release signing key.
- **AC-7** — WHILE `kailos-lab` does not exist, THE package tests SHALL run only in a disposable rootless container, never on the host.
- **AC-8** — WHEN `kailos --version` runs, THE binary SHALL print only `kailos <version>` and exit 0.
- **AC-9** — THE release signing key SHALL be a signing-only subkey that expires within one year.
- **AC-10** — THE release primary secret key SHALL NOT be stored in any CI system or repository secret.
- **AC-11** — THE `kailos-keyring` package built for releases SHALL ship the release primary public key.
- **AC-12** — THE test repository SHALL be signed and verified with a throwaway key shipped in a separate test keyring, never in the release `kailos-keyring`.

## Open questions
| # | Question | Answer |
|---|---|---|
| Q7 | Which packages in lot 1? | Minimal set: `kailos` and `kailos-keyring`; other packages come with the lot that creates them (2026-12-17). |
| Q8 | Container tests until `kailos-lab` exists? | Yes, disposable rootless container in lot 1, moved to `kailos-lab` in lot 2, never on the host (2026-12-17). |
| Q9 | What does the `kailos` package contain in lot 1, given the CLI and defaults do not exist yet and user-facing text needs Fluent (lot 3)? | A minimal Rust binary printing only `kailos <version>` (name and number, nothing to translate), plus empty `/usr/share/kailos` and `/etc/kailos`; other output waits for Fluent in lot 3 (2026-12-18). `AGENTS.md` §8 amended on 2026-12-21: bare `--version` and `--json` output are not translated. |
| Q10 | Where are packages built (AC-1): clean chroot on the host (`sudo`), or inside the disposable container? | Inside the disposable rootless podman container, `makepkg` as non-root, no `sudo` on the host; a devtools chroot comes with reproducible builds later (2026-12-18). |
| Q11 | Release key management: primary key location, CI subkey, expiry, revocation, and which key `kailos-keyring` ships (ADR needed)? | Offline primary key (encrypted media + copy, revocation certificate generated up front); signing-only subkey, 1-year expiry, stored in the protected GitHub `release` environment (maintainer approval, protected tags); `kailos-keyring` ships the primary public key; throwaway key and keyring for the test repository. ADR written with the plan (2026-12-18). |

## References
- Decisions: system packages from P1 (ADR-0062), four-stage CI (ADR-0045); other scoping notes are not public (decisions in `docs/decisions/`).
- Depends on: SPEC-0001 (workspace, CI).
