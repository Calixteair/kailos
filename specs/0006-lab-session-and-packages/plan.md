---
spec: SPEC-0006
status: draft        # draft | approved (gate 2, maintainer only)
updated: 2026-12-27
---

# Plan — SPEC-0006

## Design

### The unproven part is proven
A trial on 2026-12-22 started Hyprland 0.57.2 (Mesa 26.3) in an Arch VM with a 2D virtual display and no GPU: `Virtual-1` at 1920×1080, software rendering, desktop visible in the QMP screenshot, 600 MB of memory used in the guest. No environment variable was needed. The headless output stays as the fallback asked by AC-2.

### Hyprland scenario (AC-1 to AC-4)
`lab/scenarios/hyprland.toml` on a VM of SPEC-0005:
1. install `hyprland`, a terminal and a font (without a font, text shows as boxes);
2. log in automatically on the first console and start Hyprland with a minimal configuration written for the test, in Lua (Hyprland deprecates its former format since 0.55);
3. wait until `hyprctl` answers and lists an enabled output, open a terminal, take a screenshot with QMP;
4. if no output appears before the timeout, start again on the headless output and take the screenshot inside the guest with `grim`.

The scenario format gains two generic features: a step `else` (steps run when another one fails, the scenario going on; SPEC-0005 AC-8 is amended in this pull request so that a scenario stops at the first failed step *without a fallback*, and the test of that criterion covers both cases) and `report` (a value printed in the result). The result says `output: virtual-display` or `output: headless` (AC-3).

A check `not_uniform` on a screenshot step decodes the PNG and fails when all pixels are equal (AC-4). Decoding uses the `png` crate (MIT OR Apache-2.0).

### Packages in a VM (AC-5, AC-6)
The bats files of SPEC-0003 (`packaging/tests/`) run unchanged. `tools/pkg/test.sh` picks the lane:
- both lanes first build the packages and the signed test repository with `tools/pkg/build.sh` when `out/repo/` is missing or older than `packaging/`, as the container lane of SPEC-0003 already does;
- KVM usable: scenario `lab/scenarios/packages.toml` pushes `out/repo/`, `packaging/tests/` and `installer/` into a new VM, installs bats, runs the tests as root there;
- otherwise: the container lane of SPEC-0003, after the line `package-test: KVM not usable, running in a container`. `--lane vm|container` forces one.

The guard that keeps these tests off a developer's machine accepts a second marker, a file that only the lab writes when it prepares the VM, checked together with `systemd-detect-virt`.

## Files touched
| Path | Change | Notes |
|---|---|---|
| `lab/scenarios/hyprland.toml`, `lab/scenarios/packages.toml` | new | |
| `lab/fixtures/hyprland.lua` | new | minimal test configuration |
| `crates/kailos-lab/**`, `Cargo.lock` | edit | `else`, `report`, `not_uniform`; `png` |
| `tools/pkg/test.sh`, `packaging/tests/helper.bash`, `packaging/tests/host-guard.bats` | edit | lanes, VM marker |
| `lab/tests/hyprland.bats`, `lab/tests/packages.bats` | new | need KVM |
| `tests/lab/package-lane.bats` | new | lane choice, no KVM |
| `docs/architecture/lab.md`, `CHANGELOG.md` | edit | |

## Decisions to record
- None: this applies ADR-0008 and the SPEC-0003 tests.

## Prerequisites
- SPEC-0003 merged (PR #8): this plan edits `tools/pkg/test.sh`, `packaging/tests/helper.bash` and `packaging/tests/host-guard.bats`, which it creates.
- SPEC-0005 implemented.
- New crate `png` (and `toml` in SPEC-0005) must pass `cargo-deny`.

## Risks
| Risk | Mitigation |
|---|---|
| A Hyprland or Mesa update breaks the virtual display | the scenario runs on every weekly image; fallback to the headless output, reported |
| Software rendering slows other work | limits of SPEC-0005 |
| The two package lanes drift apart | same test files, `host-guard.bats` runs in both |

## Verification
| Criterion | Kind | Verification |
|---|---|---|
| AC-1 | bats (KVM) | `lab/tests/hyprland.bats` — scenario exits 0, PNG 1920×1080 saved, `hyprctl` answered |
| AC-2 | bats (KVM) | `lab/tests/hyprland.bats` — VM without a display device: the scenario still succeeds |
| AC-3 | bats (KVM) | `lab/tests/hyprland.bats` — the result names the output in both cases |
| AC-4 | unit test | `crates/kailos-lab/src/image_check.rs::tests::uniform_image_fails` |
| AC-5 | bats (KVM) | `lab/tests/packages.bats` — tests run in a VM, same count as in the container |
| AC-6 | bats | `tests/lab/package-lane.bats` — without KVM: container lane and message |

## Choices to confirm at gate 2
Recommended options are written into the design above; merging this plan confirms them.

| # | Choice | Recommended | Alternative |
|---|---|---|---|
| Q-A | Default lane of `just package-test` | VM when KVM is usable, container otherwise | container by default, VM on request (faster: about 18 s instead of a minute) |
| Q-B | Format of the test configuration | Lua, the current Hyprland format | the former `hyprland.conf`, deprecated upstream |
