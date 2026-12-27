---
id: ADR-0012
status: accepted
date: 2026-12-11
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0012 — Installation: archinstall first, then the kailOS script

## Context and problem statement
kailOS has to be installed on a bare Arch Linux system. The decision sets the installation flow.

## Decision outcome
Installation follows the Omarchy model: `archinstall` first, then the kailOS script; a ready-made `archinstall --config kailos.json` (btrfs, snapper, encryption) is provided.

### Consequences
- Users run `archinstall` first, then the kailOS script.
- A ready-made `kailos.json` configuration for `archinstall` is provided, with btrfs, snapper and encryption.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-11.
