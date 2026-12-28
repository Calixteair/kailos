---
id: SPEC-0008
title: Install from the Arch ISO in the VM bench
status: approved
tier: T2
author: calixteair
created: 2026-12-28
updated: 2026-12-28
adrs: [ADR-0008, ADR-0012]
supersedes: null
superseded_by: null
---

# SPEC-0008 — Install from the Arch ISO in the VM bench

## Problem
The VM bench (SPEC-0005) starts VMs from a ready Arch cloud image. An install needs the live Arch ISO, a blank disk, UEFI and a reboot into the installed system, with a disk passphrase at boot. Lot 3 is done when an install runs end to end and can be replayed: the bench must do it without a window and without touching host disks.

## For whom
- Lot 3: the live launcher and archinstall configuration (SPEC-0009), the installer (SPEC-0010) and the base desktop (SPEC-0012) tested end to end.
- Lot 6: the same scenario later runs in CI.

## Scope
- In: download and verification of an Arch ISO release; boot in UEFI mode on a blank virtual disk.
- In: scenario steps on the live system, then on the installed system after a reboot without the ISO, including the disk passphrase.
- In: a test overlay, kept apart from the shipped files: test answers and credentials, packages built from the checkout, guest access to the installed system.

## Out of scope
- What is installed: SPEC-0009, SPEC-0010, SPEC-0012.
- Dual boot with a Windows disk, Secure Boot, TPM: later specs.
- VM job on GitHub Actions and scheduled runs: lot 6.

## Acceptance criteria
- **AC-1** — WHEN an ISO scenario starts, THE lab SHALL boot the latest monthly Arch ISO release, or the pinned one, in UEFI mode on a new blank virtual disk.
- **AC-2** — IF the ISO does not match its published checksum or its signature by the Arch release key pinned in the repository, THEN THE lab SHALL delete it and exit non-zero before creating a VM.
- **AC-3** — WHILE the live system runs, THE scenario SHALL run commands in the guest and receive their output and exit code, as on other VMs.
- **AC-4** — WHEN a step asks for a reboot into the installed system, THE lab SHALL restart the VM from its disk without the ISO.
- **AC-5** — WHEN the installed system is encrypted, THE scenario SHALL unlock it and reach the installed system within the step timeout.
- **AC-6** — WHILE the installed system runs, THE scenario SHALL run commands in it through the test overlay, without changing the shipped files under test.
- **AC-7** — WHEN the end-to-end scenario runs twice from the same checkout, BOTH runs SHALL go from the ISO to a Hyprland session opened from the login prompt, on the virtual display or the headless output of SPEC-0006, and report the same step results.
- **AC-8** — WHEN an ISO scenario ends, THE lab SHALL report each step in JSON, save a screenshot of the installed system and remove the VM.
- **AC-9** — THE lab SHALL write only to the disks of its VMs, never to a host block device.
- **AC-10** — WHERE no network is available, THE lab SHALL use the ISO already in its cache after verifying it again.
- **AC-11** — IF a release package built from the checkout contains a file of the test overlay (test key, passwordless `sudo` rule, SSH key, test answers), THEN `just ci-local` SHALL fail.

## Open questions
| # | Question | Answer |
|---|---|---|
| Q1 | How does the lab reach the live system? | cloud-init of the Arch ISO with a throwaway SSH key per VM, then the same path as other VMs; the installed system is reached through the test overlay (AC-6) (2026-12-28, recommended, two agent reviews). |
| Q2 | ISO freshness? | The latest monthly release, cached and verified, downloaded again only when a newer one exists; a release can be pinned (AC-1, AC-10) (2026-12-28, recommended, two agent reviews). |
| Q3 | Do the default limits (SPEC-0005 AC-17, 15 GB of disk) fit an ISO and an install disk? | ISO VMs count against the same limits; the ISO cache is outside the VM disk budget. If a measurement in the plan shows they do not fit, SPEC-0005 AC-17 is amended in the same pull request (2026-12-28). |

## References
- Decisions: ADR-0008 (one container), ADR-0012 (archinstall then the kailOS script).
- Related specs: SPEC-0005 (VM bench), SPEC-0009, SPEC-0010, SPEC-0012.
