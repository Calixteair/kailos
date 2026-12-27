---
id: ADR-0022
status: accepted
date: 2026-12-11
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0022 — Packages from pacman and AUR, own linker, no Nix

## Context and problem statement
kailOS has to install software and place configuration files. The decision names the tools.

## Decision outcome
Packages come from pacman and the AUR, and configuration files are linked by kailOS's own linker; Nix and home-manager are not used.

### Consequences
- Software comes from pacman and the AUR.
- Configuration files are linked by kailOS's own linker.
- Nix and home-manager are not used.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-11.
