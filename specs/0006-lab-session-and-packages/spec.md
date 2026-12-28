---
id: SPEC-0006
title: Hyprland session and package tests in the VM bench
status: implemented
tier: T2
author: calixteair
created: 2026-12-22
updated: 2026-12-27
adrs: []
supersedes: null
superseded_by: null
---

# SPEC-0006 — Hyprland session and package tests in the VM bench

## Problem
The VM bench (SPEC-0005) proves that a clean Arch VM can be driven and observed, not that it can show what kailOS is about. No upstream source confirms that Hyprland starts on a virtual display without a GPU, and lots 3 to 5 depend on the answer. The package tests of SPEC-0003 also run only in a container, where nothing boots.

## For whom
- Lots 3 to 5: a known way to start, capture and check a Hyprland session.
- The maintainer and AI agents: packages checked on a system that really boots.
- Contributors without KVM: package tests that still run.

## Scope
- In: a scenario that starts Hyprland in a VM without a GPU and captures it.
- In: the package tests of SPEC-0003 run in a VM, with the container kept as second lane.

## Out of scope
- kailOS configuration, bar and themes: lot 4.
- GPU-accelerated VM, animation and latency measurements: later specs.
- VM job on GitHub Actions: lot 6.

## Acceptance criteria
- **AC-1** — WHEN the Hyprland scenario runs in a VM without a GPU, THE lab SHALL save a screenshot of the running Hyprland session.
- **AC-2** — IF Hyprland does not start on the virtual display, THEN THE scenario SHALL start it without a display device, on a software KMS output (headless).
- **AC-3** — WHEN the Hyprland scenario ends, THE lab SHALL report which output Hyprland actually uses, virtual display or headless.
- **AC-4** — IF the screenshot holds a single uniform colour, THEN THE scenario SHALL fail.
- **AC-5** — WHEN `just package-test` runs on a machine with KVM, THE package tests of SPEC-0003 SHALL run in a disposable VM.
- **AC-6** — WHERE KVM is not usable, THE command `just package-test` SHALL run the same tests in the disposable container of SPEC-0003 and say so.

## Open questions
| # | Question | Answer |
|---|---|---|
| Q1 | If Hyprland does not start on the virtual display without a GPU, is its headless output acceptable? | Yes, documented as a fallback: enough to test the bar, themes and shortcuts (AC-2, AC-3) (2026-12-22, from SPEC-0005 Q2). Amended 2026-12-27: Hyprland 0.57 aborts without any DRM device, so the headless session runs on the kernel `vkms` software KMS device (see the plan amendment). |
| Q2 | Keep the container lane for package tests? | Yes, for contributors without KVM and for pull requests until the VM job of lot 6 (AC-6) (2026-12-22, from SPEC-0005 Q3). |

## References
- Scoping notes (not public; decisions in `docs/decisions/`): VM bench research (2026-12-12), display options without a GPU.
- Depends on: SPEC-0003 (package tests), SPEC-0005 (VM bench).
