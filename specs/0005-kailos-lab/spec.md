---
id: SPEC-0005
title: Disposable VM test bench (kailos-lab)
status: implemented
tier: T2
author: calixteair
created: 2026-12-22
updated: 2026-12-27
adrs: [ADR-0008]
supersedes: null
superseded_by: null
---

# SPEC-0005 — Disposable VM test bench (`kailos-lab`)

## Problem
The installer, the core and the modules change a whole system: they must never run on a developer's machine (`AGENTS.md` §5), and a container cannot test a boot, a login or a Hyprland session. No tool today gives a clean Arch VM, drives it and shows its screen. Lots 3 to 6 cannot be verified without one.

## For whom
- AI agents and the maintainer: create, drive, observe and destroy a VM from the command line, without a window.
- Lots 3 to 6: a place where install scenarios, the core, `kailosd` and measurements run.

## Scope
- In: `kailos-lab`, a Rust dev tool of the workspace, not shipped: images, VM life cycle, commands in the guest, screenshots, keyboard, snapshots, scenarios.
- In: weekly refresh of the Arch image, resource limits that protect the desktop.

## Out of scope
- Hyprland session in a VM, package tests in a VM: SPEC-0006.
- Installer scenarios (`--answers`) and booting an ISO: lot 3.
- VM job on GitHub Actions: lot 6. Measurements (`bench`) and budgets: lots 5 and 6.
- Fake Windows disk, Secure Boot, TPM, GPU-accelerated profile: later specs.
- MCP server on top of the tool: later, if the command line is not enough.

## Acceptance criteria
- **AC-1** — WHEN `kailos-lab smoke` runs on a machine with KVM, THE lab SHALL start a clean Arch VM, save a screenshot of it, destroy it and exit 0.
- **AC-2** — IF a downloaded base image does not match its published checksum and signature, THEN THE lab SHALL delete it and exit non-zero.
- **AC-3** — WHEN a VM is created, THE lab SHALL leave the base image unchanged and write only to a disposable disk of that VM.
- **AC-4** — WHEN `kailos-lab exec <vm> -- <command>` runs, THE lab SHALL return the standard output, standard error and exit code of the command run in the guest.
- **AC-5** — WHEN `kailos-lab shot <vm>` runs, THE lab SHALL write a PNG of the virtual display, even if the guest has no network.
- **AC-6** — WHEN `kailos-lab key <vm> <keys>` runs, THE guest SHALL receive the keys from its virtual keyboard.
- **AC-7** — WHEN a snapshot is restored, THE VM SHALL no longer contain any change made after that snapshot.
- **AC-8** — WHEN `kailos-lab run <scenario>` runs, THE lab SHALL execute the steps of the scenario on a new VM and exit non-zero at the first failed step that has no fallback, naming it.
- **AC-9** — IF a step fails or times out, THEN THE lab SHALL keep the serial log and a last screenshot and print their paths.
- **AC-10** — WHEN `kailos-lab rm <vm>` runs, THE lab SHALL leave no process and no file of that VM.
- **AC-11** — THE lab SHALL never open a window on the host.
- **AC-12** — WHILE a VM runs, THE lab SHALL expose its ports on the loopback address only and give the guest no write access to host files.
- **AC-13** — IF KVM is not usable, THEN THE lab SHALL exit non-zero before creating anything and say how to enable it.
- **AC-14** — THE lab SHALL need only podman and access to KVM on the host.
- **AC-15** — WHEN a VM is created and the updated Arch image is older than seven days, THE lab SHALL rebuild that image first.
- **AC-16** — WHERE a package date is pinned, THE lab SHALL build the updated image from the Arch archive of that date.
- **AC-17** — IF creating a VM would exceed the limits (by default 3 running VMs, 4 GB of RAM and 4 cores each, 15 GB of disk in total), THEN THE lab SHALL refuse and name the limit.
- **AC-18** — WHERE `--json` is given, THE lab SHALL print one JSON object with the result of the command.

## Open questions
| # | Question | Answer |
|---|---|---|
| Q1 | Where does QEMU run: the host's own packages, or the `kailos-dev` image with `/dev/kvm` passed through? | In the image: same version everywhere, nothing to install on the host (AC-14) (2026-12-22). |
| Q2 | If Hyprland does not start on the virtual display without a GPU? | Moved to SPEC-0006 (2026-12-22). |
| Q3 | Contributors without KVM: keep the container lane for package tests? | Moved to SPEC-0006 (2026-12-22). |
| Q4 | Image freshness: weekly rebuild, or a pinned Arch archive date? | Weekly rebuild, with an optional pinned date when Arch breaks (AC-15, AC-16) (2026-12-22). |
| Q5 | Default resource limits? | 3 VMs, 4 GB and 4 cores each, 15 GB of disk in total (AC-17) (2026-12-22). |
| Q6 | Split the spec? | Yes: the bench here; Hyprland session and package tests in SPEC-0006, so the uncertain part does not block the rest (2026-12-22). |

## References
- Decisions: `kailos-lab` in Rust, in the workspace (ADR-0040); other scoping notes are not public (decisions in `docs/decisions/`).
- Related specs: SPEC-0001 (check image), SPEC-0006 (session and package tests).
