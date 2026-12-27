---
id: ADR-0036
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0036 — Limine with limine-snapper-sync as bootloader

## Context and problem statement
kailOS needs a bootloader. The decision names Limine with `limine-snapper-sync`, for bootable snapshots and Windows dual boot.

## Decision outcome
Limine with `limine-snapper-sync` is the bootloader, chosen for bootable snapshots and Windows dual boot.

### Consequences
- Snapshots are bootable.
- Windows dual boot is supported by the chosen bootloader.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
