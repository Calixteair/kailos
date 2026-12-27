---
spec: SPEC-0006
status: approved     # draft | approved (gate 2, maintainer only)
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

### Amendment 2026-12-27 (found while implementing)
- **Headless fallback is a vkms-backed session.** Hyprland 0.57 aborts without any DRM device (`CBackend::create() failed`), so `hyprctl output create headless` alone cannot work. The fallback loads the kernel module `vkms` (a software KMS device), restarts the session and reports `output: headless`.
- **No display device.** With `-vga none`, the QMP screendump returns a 640×384 console image that is not uniform, so `not_uniform` on it proves nothing. The scenario therefore also captures inside the guest with `grim` and brings the file out with a new `pull = { src, label }` step.
- **Scenario format** gains `[vm] display` and `run … --no-display` (forces `display = false`), besides `else`, `report`, `pull` and `check = "not_uniform"`. `push` copies directories (`scp -r`: the destination must not exist, its parent must).
- **Resolution.** `preferred` gave 1280×800: the configuration forces 1920x1080.
- **Ready image.** It carries a provisioning version in its file name (`ready/<date>-v<VERSION>.qcow2`, `seed::VERSION` = 3); an image of another version is never reused nor overwritten, so a VM built on it keeps its backing file, and it is pruned once unused. Its root disk is grown to 8 GiB (`ROOT_DISK_SIZE`) before provisioning: Hyprland did not fit in 1.8 GB.
- **`justfile`** uses `set positional-arguments`, so `just lab exec vm -- sh -c 'a; b'` reaches the guest intact (the `;` part used to run on the host).

### Packages in a VM (AC-5, AC-6)
The bats files of SPEC-0003 (`packaging/tests/`) run unchanged. `tools/pkg/test.sh` picks the lane:
- both lanes first build the packages and the signed test repository with `tools/pkg/build.sh` when `out/repo/` is missing or was built from another commit than `HEAD` (`out/repo/.source-commit`; `build.sh` packages `git archive HEAD`), and warn about uncommitted changes (amended 2026-12-27: SPEC-0003 only asked to run `just packages` first);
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
| `tools/pkg/build.sh` | edit | writes the packaged commit to `out/repo/.source-commit` (test builds) |
| `tools/lab/run.sh`, `tests/lab/run.bats`, `justfile` | edit | container recreated for another checkout; recipe arguments passed intact |
| `lab/tests/hyprland.bats`, `lab/tests/packages.bats` | new | need KVM |
| `tests/lab/package-lane.bats` | new | lane choice, no KVM |
| `crates/kailos-lab/src/{seed,image}.rs` | edit | provisioning version, 8 GiB disk |
| `justfile` | edit | `package-test` arguments, `positional-arguments` |
| `docs/architecture/lab.md`, `lab/README.md`, `CHANGELOG.md` | edit | |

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
| AC-1 | bats (KVM) | `lab/tests/hyprland.bats` — "hyprland starts on the virtual display, 1920x1080, and the result says so": exit 0, PNG 1920×1080 saved, `hyprctl` answered |
| AC-2 | bats (KVM) | `lab/tests/hyprland.bats` — "without a display device the scenario still succeeds and takes a screenshot in the guest" (`--no-display`; vkms fallback) |
| AC-3 | bats (KVM) + integration | `lab/tests/hyprland.bats` (same two tests: `output: virtual-display` and `output: headless`); `crates/kailos-lab/tests/scenario.rs` for `report` |
| AC-4 | unit test | `crates/kailos-lab/src/image_check.rs::tests::uniform_image_fails`, `an_image_with_two_colours_passes`, `grey_alpha_and_16_bit_images_are_normalised`, `palette_images_compare_the_colours_not_the_indexes`; `scenario.rs::pull_copies_a_guest_file_and_a_uniform_check_triggers_the_fallback` |
| AC-5 | bats (KVM) + bats | `lab/tests/packages.bats` — "the package tests run in a VM and count as many tests as the container lane"; `tests/lab/package-lane.bats` — VM lane, exit code, `--lane`, build trigger, `--repo-setup` |
| AC-6 | bats | `tests/lab/package-lane.bats` — "without usable KVM the container lane runs after the exact message", "a KVM device without read and write access counts as unusable" |

## Choices to confirm at gate 2
Recommended options are written into the design above; merging this plan confirms them.

| # | Choice | Recommended | Alternative |
|---|---|---|---|
| Q-A | Default lane of `just package-test` | VM when KVM is usable, container otherwise | container by default, VM on request (faster: about 18 s instead of a minute) |
| Q-B | Format of the test configuration | Lua, the current Hyprland format | the former `hyprland.conf`, deprecated upstream |
