---
id: ADR-0087
status: accepted
date: 2026-12-28
decision-makers: calixteair
specs: [SPEC-0003, SPEC-0010, SPEC-0012]
scoping-migration: false
supersedes: null
---

# ADR-0087 — Package files in directories read by a system mechanism

## Context and problem statement
`AGENTS.md` C-27 and SPEC-0003 AC-4 kept kailOS package files under `/usr/bin`, `/usr/share/kailos` and `/etc/kailos`. The installer needs a login hook (`/etc/profile.d`) and a greetd configuration, whose file `/etc/greetd/config.toml` belongs to the greetd package; `kailosd` will need systemd units. Can kailOS packages ship files elsewhere?

## Decision drivers
- Files tracked by pacman, removed with their package.
- Never overwrite a file owned by another package.

## Considered options
1. Allow files named `kailos*` in directories read by a system mechanism (systemd units and drop-ins, `/etc/profile.d`, Wayland session files), never another package's file.
2. Keep the three trees and write those files from scripts at install time.

## Decision outcome
Chosen option: **1**, recorded as a dated amendment of C-27 and of SPEC-0003 AC-4. greetd is configured by a systemd drop-in that points it to a configuration under `/etc/kailos`.

### Consequences
- Good: every system file kailOS adds is tracked by pacman and goes away with its package.
- Bad: the list of allowed directories must be kept explicit and checked by the package tests.

### Confirmation
`packaging/tests/install.bats` (SPEC-0003 AC-4) checks the allowed directories and the `kailos*` names.
