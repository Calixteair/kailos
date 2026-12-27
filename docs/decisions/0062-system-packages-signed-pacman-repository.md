---
id: ADR-0062
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: [SPEC-0003]
scoping-migration: true
supersedes: [ADR-0032, ADR-0044]
---

# ADR-0062 — System packages from P1 with a signed pacman repository

## Context and problem statement
kailOS needs a delivery and update model. This decision installs system packages from P1 and distributes them through a GPG-signed pacman repository.

## Decision outcome
System packages from P1: binaries in `/usr/bin/kailos*`, defaults in `/usr/share/kailos`, system config in `/etc/kailos`, user overrides and user-added sources in the home directory; a GPG-signed pacman repository `[kailos]` hosted on GitHub Releases, with `[kailos]` (stable) and `[kailos-testing]` (beta) channels and dev from `main`, added through an `Include` line in `pacman.conf`; `kailos update` is a transactional `pacman -Syu` plus sources, migrations and checks; paths resolve through XDG.

### Consequences
- Binaries, defaults and system configuration have fixed system locations, while user overrides stay in the home directory.
- Stable, testing and dev channels exist, and `kailos update` is a transactional `pacman -Syu` plus sources, migrations and checks.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
