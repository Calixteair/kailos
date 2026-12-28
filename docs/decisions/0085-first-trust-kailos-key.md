---
id: ADR-0085
status: accepted
date: 2026-12-28
decision-makers: calixteair
specs: [SPEC-0009]
scoping-migration: false
supersedes: null
---

# ADR-0085 — First trust in the kailOS key: GitHub and a full fingerprint

## Context and problem statement
A user who installs kailOS starts from the official Arch ISO, which does not know the kailOS signing key (ADR-0004). Every package after that is checked by pacman, but the key itself must be trusted once. How does the user get that first trust?

## Decision drivers
- No server other than GitHub (C-15); no `curl | bash`, every download verified (C-27).
- A wrong key must stop the install without asking the user to compare 40 hexadecimal characters by eye.
- The project has no domain of its own before P4.

## Considered options
1. Key fetched from GitHub, locked by its full fingerprint written in the documented commands.
2. The same, plus a mandatory comparison with a second channel (key server or release notes).
3. Web Key Directory on a project domain.

## Decision outcome
Chosen option: **1**. The documented commands fetch the public key from the GitHub repository and run `pacman-key --lsign-key` with the full fingerprint, which fails if the fetched key is another one. The anchor is trust on first use over HTTPS to github.com.

### Consequences
- Good: one copy-paste on the live ISO; a swapped key file alone stops the install.
- Bad: someone with write access to the repository can change the key and the fingerprint together; ADR-0004 does not cover that case. A second channel or WKD can be added later by a new ADR. To narrow that risk, a change to the published fingerprint or to the key files is merged by the maintainer only, never under the delegation of ADR-0084.

### Confirmation
SPEC-0009 AC-1, AC-2 and AC-12: the bench runs with a test key, and CI checks that the documented fingerprint matches `kailos-keyring`.

## Pros and cons of the options
### Option 2
- Good: resists a compromised repository.
- Bad: more friction on a text console, and no second channel is maintained yet.

### Option 3
- Good: standard discovery, independent of the repository.
- Bad: needs a domain (P4) and a server other than GitHub.
