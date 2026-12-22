---
id: ADR-0001
status: accepted
date: 2026-12-21
decision-makers: calixteair
specs: [SPEC-0001]
scoping-migration: false
supersedes: null
---

# ADR-0001 — All checks run in one Arch development image with rootless podman

## Context and problem statement
kailOS targets Arch Linux, but contributors (and the maintainer, for now) develop on other distributions. Format, lint, tests, shellcheck, licence and secret scans must give the same answer on every machine and in CI. Where do the checks run?

## Decision drivers
- One source of truth: the same tool versions locally and in CI.
- Test against the real target (Arch packages and paths).
- No root daemon and nothing installed system-wide beyond a container runtime.
- Unchanged when the developer machine itself runs kailOS.

## Considered options
1. One Arch image `kailos-dev` run with rootless podman, locally and in CI
2. Tools installed on the host, CI on the runner's distribution
3. Same image run with Docker

## Decision outcome
Chosen option: **one Arch image `kailos-dev` with rootless podman**, because it is the only option that tests the real target with identical versions everywhere, without a root daemon.

### Consequences
- Good: the host needs only `git`, `just` and `podman`; CI and local runs cannot drift.
- Good: the Rust toolchain is pinned by `rust-toolchain.toml` and baked into the image.
- Bad: container start adds latency to hooks (mitigated by named volumes for the cargo cache and `target/`).
- Bad: the Arch base is rolling; the image is rebuilt when its inputs change and at least weekly in CI.

### Confirmation
`justfile` recipes call `tools/dev/run.sh`; `.github/workflows/ci.yml` builds the same `tools/dev/Containerfile` and runs `just ci-local`.

## Pros and cons of the options
### Arch image with rootless podman
- Good: identical tools everywhere, real target, no daemon, no root.
- Bad: one more layer to understand; first build downloads a few hundred MB.

### Tools on the host
- Good: fastest feedback, nothing to build.
- Bad: versions differ per machine and from CI; Arch-specific checks cannot run on other hosts.

### Docker
- Good: widely known.
- Bad: root daemon by default; not needed since podman runs the same images rootless.

## More information
Plan: `specs/0001-repo-skeleton/plan.md` (choice Q-A).
