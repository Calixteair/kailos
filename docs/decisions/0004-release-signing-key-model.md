---
id: ADR-0004
status: accepted
date: 2026-12-18
decision-makers: calixteair
specs: [SPEC-0003]
scoping-migration: false
supersedes: null
---

# ADR-0004 — Release signing key: offline primary, one-year signing subkey in CI

## Context and problem statement
kailOS ships signed pacman packages and a signed repository database. Users trust the key shipped in `kailos-keyring`. CI must sign releases without becoming the place where that trust can be stolen. Where do the keys live, what does CI hold, and what does the keyring ship?

## Decision drivers
- A CI compromise must not hand over the root of trust.
- Releases stay automated (stage 4, triggered by a maintainer tag).
- Rotation and revocation are possible without asking every user to trust a new key.
- Tests never touch release keys.

## Considered options
1. Offline certify-only primary key; signing-only subkey (one-year expiry) in a protected CI environment; keyring ships the primary public key
2. A single signing key stored in CI
3. Signing on the maintainer's machine for every release

## Decision outcome
Chosen option: **offline primary, one-year signing subkey in CI**:
- The ed25519 primary key can only certify. It lives on encrypted offline media with a second copy. Its revocation certificate is generated at creation.
- An ed25519 signing-only subkey expires within one year. Only its secret part is stored, in the GitHub environment `release`, which requires the maintainer's approval and accepts only protected `v*` tags.
- `kailos-keyring` ships the primary public key, so users trust the primary. Subkeys can be rotated by publishing an updated public key, without a new trust decision.
- The test repository uses a throwaway key generated at test time, shipped only in a separate `kailos-test-keyring`.

### Consequences
- Good: stealing the CI secret gives at most a subkey that can be revoked and expires within a year. The primary key, and with it user trust, stays offline.
- Good: releases remain one tag away, with an approval step.
- Bad: a yearly ceremony (new subkey, updated public key, new `kailos-keyring` release).
- Bad: losing both offline copies of the primary key means a new key and a new trust decision for every user.

### Confirmation
`tools/pkg/check-release-key.sh` runs in `release.yml` before signing. It refuses a secret primary key and a subkey valid for more than one year. `tests/ci/workflows.bats` checks that only `release.yml` reads secrets. The procedure is in `docs/process/release-key.md`.

## Pros and cons of the options
### Offline primary + CI subkey
- Good: bounded blast radius, automated releases, rotation without re-trust.
- Bad: more steps to set up and to rotate.

### Single key in CI
- Good: simplest.
- Bad: a CI leak compromises user trust permanently; revocation needs a new key everywhere.

### Signing on the maintainer's machine
- Good: no secret in CI.
- Bad: manual releases, and the key sits on a daily-use machine.

## More information
Specification: `specs/0003-signed-packages/spec.md` (Q11) and its plan.
