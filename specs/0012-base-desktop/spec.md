---
id: SPEC-0012
title: Base desktop installed by the installer
status: planned
tier: T2
author: calixteair
created: 2026-12-28
updated: 2026-12-28
adrs: [ADR-0020, ADR-0029, ADR-0086, ADR-0087]
supersedes: null
superseded_by: null
---

# SPEC-0012 — Base desktop installed by the installer

## Problem
The installer (SPEC-0010) needs something to install. Lot 3 ends with a system that boots to a login screen and opens a Hyprland session; the core configuration and themes come in lot 4. The packages for that session depend on the hardware (GPU), and a VM has no real GPU, so the choice must be checkable without the hardware.

## For whom
- End users: a working session on their GPU after install.
- Lots 4 and 5: a session to put the core, the bar and `kailosd` into.

## Scope
- In: GPU detection at install time and the matching drivers and video acceleration (ADR-0029, second layer).
- In: greetd with tuigreet as login manager and Hyprland, installed as installer steps (SPEC-0010); greetd is enabled by the last step.

## Out of scope
- CPU microcode and zram: set by archinstall (SPEC-0009 AC-11), not done twice.
- Core configuration, themes, bar: lot 4. Optimised repositories: the `performance` module (ADR-0029).
- Snapshot entries in Limine: a later spec.

## Acceptance criteria
- **AC-1** — WHEN the installer detects an AMD, Intel or Nvidia GPU, THE install steps SHALL add the drivers and video acceleration packages for it, and the summary SHALL name them.
- **AC-2** — IF no known GPU is detected, THEN THE install SHALL add no GPU driver and the summary SHALL say so.
- **AC-3** — THE GPU choice SHALL be checkable for each GPU case without the hardware.
- **AC-4** — WHEN the install has finished and the system boots, THE system SHALL show the greetd login on the console; IF the install has not finished, THEN greetd SHALL not be enabled.
- **AC-5** — WHEN the user logs in at that prompt, THE system SHALL start a Hyprland session for that user, on the virtual display or the headless output of SPEC-0006 in the VM bench.
- **AC-6** — THE install steps SHALL add only Hyprland, greetd, tuigreet and the GPU packages of AC-1, each from the official repositories or `[kailos]`, with full system upgrades only (no partial `pacman -Sy`).

## Open questions
| # | Question | Answer |
|---|---|---|
| Q1 | Login manager? | greetd with tuigreet: small, text mode, no GPU or compositor needed, works in the VM bench; two passwords at boot with LUKS (2026-12-28, maintainer). |
| Q2 | Nvidia: open kernel modules or the proprietary driver? | Decided in the plan from current Arch guidance for each GPU generation (2026-12-28). |

## References
- Decisions: ADR-0020 (core rule), ADR-0029 (hardware layers), ADR-0086.
- Related specs: SPEC-0008 (end to end), SPEC-0009, SPEC-0010.
