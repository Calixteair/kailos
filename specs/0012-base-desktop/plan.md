---
spec: SPEC-0012
status: approved        # draft | approved (gate 2, maintainer only)
updated: 2026-12-28
---

Lot 3 merge order: SPEC-0007, SPEC-0011, SPEC-0008, SPEC-0009, then SPEC-0010 and SPEC-0012 as one batch (shared `installer/lib/steps.sh`, `summary.sh` and `packaging/kailos-installer/`). Guest tests live in `lab/tests-iso/install.bats` and the scenario in `lab/scenarios/install.toml`, owned by the SPEC-0008 plan; this plan names the cases. The end-to-end scenario `lab/scenarios/install.toml` and the end-to-end cases of `lab/tests-iso/install.bats` are a last batch, after SPEC-0010 and SPEC-0012, owned by the second batch of the SPEC-0008 plan.

# Plan — SPEC-0012

## Design

### Facts checked on 2026-12-28 (C-4)
From the Arch package database and wiki read that day: `hyprland 0.57.2-6` ships `/usr/bin/start-hyprland` and `/usr/share/wayland-sessions/hyprland.desktop` whose `Exec` is `start-hyprland` (watchdog wrapper, upstream tutorial: "start `start-hyprland` in your TTY", never as root); it depends on `mesa` and `opengl-driver`, so Mesa is always present. `greetd 0.10.3` installs `/etc/greetd/config.toml` (default greeter `agreety`, a pacman backup file), `greetd.service` (upstream unit: `ExecStart=greetd`, `Conflicts=getty@tty1.service`, `Alias=display-manager.service`) and a sysusers entry for `greeter`; `greetd --config <file>` exists (upstream man page); `greetd-tuigreet 0.11.2` ships `/usr/bin/tuigreet` and a `tmpfiles.d` entry, and the Arch wiki sets `command = "tuigreet --cmd <session>"` in `[default_session]`. `vulkan-radeon`, `vulkan-intel`, `vulkan-nouveau` (all 26.3.3), `intel-media-driver` (26.3.5, Broadwell and newer), `nvidia-open` (620.85.02, for the `linux` kernel), `nvidia-open-dkms`, `nvidia-utils`, `libva-nvidia-driver` exist in `extra`; `mesa` provides `libva-mesa-driver`, so AMD VA-API needs nothing more. Arch wiki NVIDIA table: Turing, Ampere, Ada, Blackwell use `nvidia-open`; Volta, Pascal, Maxwell need `nvidia-580xx-dkms` (AUR only); older ones are unsupported. `nvidia-utils` enables `modeset` and `fbdev` by default (wiki). Not verified: the PCI device-id boundary for Turing (`0x1e00`, from the generation tables the author remembers: the first implementation task checks a sample of ids against `pci.ids`), tuigreet on a console with boot messages (checked by the lab screenshot), and `start-hyprland` launched by greetd under a virtual display (SPEC-0008 AC-7).

### GPU detection, testable without hardware (AC-1 to AC-3)
`installer/lib/gpu.sh`, pure functions on text:
- `gpu_facts_real` prints one line per PCI display device from `/sys/bus/pci/devices/*/{vendor,device,class}` where the class starts with `0x03` (VGA `0300`, 3D `0302`): `vendor device`, lowercase hex. No `lspci` (not guaranteed, and sysfs is stable ABI).
- `gpu_classify <kernels>` reads those lines and prints `amd`, `intel`, `nvidia-open`, `nvidia-open-dkms`, `nvidia-legacy` (deduplicated). Both ids are checked against `^[0-9a-f]{4}$` before any arithmetic (`$((16#$id))`); a malformed line is ignored. `1002` is AMD, `8086` Intel, `10de` Nvidia: `device >= 0x1e00` is `nvidia-open` when the only kernel is `linux`, else `nvidia-open-dkms`; lower is `nvidia-legacy`. Any other vendor (virtio `1af4`, QXL `1b36`, VMware `15ad`, bochs `1234`) classifies as nothing.
- `gpu_packages` maps each class to the data file `installer/packages/gpu-<class>.list` (file name = class name, so no list exists without a class; the test checks both directions): `amd`: `vulkan-radeon`; `intel`: `vulkan-intel intel-media-driver`; `nvidia-open`: `nvidia-open nvidia-utils libva-nvidia-driver`; `nvidia-open-dkms`: `nvidia-open-dkms nvidia-utils libva-nvidia-driver` plus `<kernel>-headers` per kernel (a `{kernel}-headers` line expanded by the function); `nvidia-legacy`: `vulkan-nouveau` (nouveau is in Mesa; the proprietary legacy driver is AUR-only and the installer installs no AUR package). Hybrid laptops get the union; PRIME or switching is not configured (a later module).
- `summary_gpu` prints one line per class and the package names (`install-summary-gpu`), or `install-summary-gpu-none` when nothing is detected (AC-2). The installer's `packages` step reads the same function, so the summary and the transaction cannot disagree.
- A fixture table `packaging/tests/fixtures/gpu-cases.tsv` lists each case (`amd-radeon`, `intel-iris`, `nvidia-turing`, `nvidia-ampere`, `nvidia-pascal`, `hybrid-intel-nvidia`, `hybrid-amd-nvidia`, `virtio`, `vmware`, `none`, `nvidia-dkms-kernel`) with sample ids, kernels and the expected packages; a test asserts that every class the code can output has at least one row (AC-3).

### Session packages and login (AC-4 to AC-6)
- `installer/packages/session.list`: `hyprland greetd greetd-tuigreet`, exactly these three (AC-6); GPU lists as above. The `packages` step of SPEC-0010 runs one `sudo pacman -Syu --needed --noconfirm` over session plus GPU packages. Repositories: `core`, `extra`, or `[kailos]`; a container test checks each name with `pacman -Si` and its repository.
- greetd is configured without touching its package's files. `kailos-installer` ships `/etc/kailos/greetd.toml` and the drop-in `/usr/lib/systemd/system/greetd.service.d/kailos.conf` (allowed by C-27 as amended, ADR-0087):
```
[Service]
ExecStart=
ExecStart=/usr/bin/greetd --config /etc/kailos/greetd.toml
```
with `greetd.toml`: `[terminal] vt = 1` and `[default_session] command = "tuigreet --time --cmd start-hyprland"`, `user = "greeter"`. `/etc/greetd/config.toml` is never read or written by kailOS, so there is no `greetd-config` step and no `.pacnew` case. `start-hyprland` is what upstream and the shipped session file run (watchdog restart after a crash). `--remember` is left out in lot 3.
- **Enabled last.** `finish` is the last step: `sudo systemctl enable greetd.service`, then the `installed` marker. Before it, greetd is never enabled and never started by the installer, so the console login stays available for resume (SPEC-0010 hook). If the machine is rebooted between the two commands, greetd starts on tty1 and the hook still runs on tty2: `finish` is idempotent.
- After reboot the greetd prompt shows on tty1 (and the LUKS prompt came first: two passwords, Q1 of the spec). A login starts `start-hyprland` as that user; in the bench the display is the virtual one or the vkms headless fallback of SPEC-0006, the session being opened by the SPEC-0008 scenario.

## Files touched
| Path | Change | Notes |
|---|---|---|
| `installer/lib/gpu.sh` | new | detection, classes, packages, summary |
| `installer/packages/{session,gpu-amd,gpu-intel,gpu-nvidia-open,gpu-nvidia-open-dkms,gpu-nvidia-legacy}.list` | new | data, one package per line |
| `installer/greetd/{kailos.conf,greetd.toml}` | new | drop-in and greeter configuration, packaged by `kailos-installer` |
| `packaging/tests/build.bats`, `packaging/tests/install.bats`, `tools/pkg/build.sh` | edit | allowed locations (`/usr/lib/systemd/system/greetd.service.d/`, `/etc/kailos/`) and package set; same lines as the SPEC-0010 plan, one batch |
| `installer/lib/steps.sh`, `installer/lib/summary.sh` | new in SPEC-0010 | the `packages` and `finish` steps call these; same batch |
| `locale/{en,fr}/install.ftl` | edit | `install-summary-gpu*` |
| `packaging/tests/gpu.bats`, `packaging/tests/session-packages.bats`, `packaging/tests/fixtures/gpu-cases.tsv` | new | container |
| `tests/ci/installer-rules.bats` | edit | no partial upgrade |
| `docs/architecture/install.md`, `CHANGELOG.md` | edit | hardware detection section |

## Decisions to record
- ADR-0093: Nvidia policy: `nvidia-open` for Turing and newer (PCI id `>= 0x1e00`) on the `linux` kernel (dkms variant for others), and greetd configured by a drop-in plus `/etc/kailos/greetd.toml`; older Nvidia gets nouveau/NVK only; the AUR legacy driver is never installed by the core. This answers spec Q2.
- No other ADR.

## Risks
| Risk | Mitigation |
|---|---|
| Wrong generation boundary for a few Nvidia ids | table test on sample ids from `pci.ids`; a wrong class only picks nouveau or the open module, both recoverable |
| `nvidia-open` needs the matching kernel | package set chosen from the installed kernels; archinstall config pins `linux` |
| Pre-Broadwell Intel has no VA-API from `intel-media-driver` | Mesa and `vulkan-intel` still work; `libva-intel-driver` is a choice below |
| tuigreet is overwritten by console messages | screenshot in the lab; `vt = 1` kept, boot messages are a later polish (wiki: `console=` options) |
| A `greetd` update changes its unit | the drop-in clears `ExecStart` and sets it again; the lab case "greetd shows its prompt" runs on each image |
| `-Syu` pulls a new kernel while the session package set changes | the transaction is one, and snap-pac plus the explicit snapshots bracket it |
| Upstream renames a package (`libva-mesa-driver` was merged into `mesa`) | the container test fails on a missing name before a release |

## Verification
| Criterion | Kind | Verification |
|---|---|---|
| AC-1 | bats (container) | `packaging/tests/gpu.bats` — "amd, intel, nvidia-open and hybrid cases produce the expected packages and the summary names them" |
| AC-2 | bats (container) | `packaging/tests/gpu.bats` — "virtio, vmware and no device add no GPU package and the summary says so" |
| AC-3 | bats (container) | `packaging/tests/gpu.bats` — "every class `gpu_classify` can output has a row in gpu-cases.tsv, and every `gpu-<class>.list` file names a class and vice versa", the table runs without any hardware |
| AC-4 | bats (container) + VM | `packaging/tests/installer-run.bats` — a failing step leaves `systemctl enable greetd` uncalled, `finish` last and idempotent; `lab/tests-iso/install.bats` (end-to-end batch) case "greetd is enabled only after the install and shows its prompt" (`verifies: SPEC-0012/AC-4`) |
| AC-5 | VM | `lab/tests-iso/install.bats` (end-to-end batch) case "login at the greetd prompt opens a Hyprland session on the virtual display or the headless output" (`verifies: SPEC-0012/AC-5`, last steps of `lab/scenarios/install.toml`: `wait lab-hypr hyprctl version`, screenshot `not_uniform`, SPEC-0008 AC-7) |
| AC-6 | bats (container) + CI | `packaging/tests/session-packages.bats` — `session.list` equals the three names and each GPU name resolves in `core`, `extra` or `kailos`; `tests/ci/installer-rules.bats` — no `pacman -Sy` without `u` and no `--refresh` alone in `installer/`, with one exception allowed by exact match: the `pacman -Sy --noconfirm kailos-live` line of `installer/live/trust-block.sh` (SPEC-0009 plan, package `kailos-live` only); any other `-Sy`, including a changed line in that file, fails |

## Choices to confirm at gate 2
| # | Choice | Recommended | Alternative |
|---|---|---|---|
| Q-A | Pascal and older Nvidia | nouveau/NVK only, no AUR package | offer `nvidia-580xx-dkms` through a module later (AUR, needs the AUR ADR) |
| Q-B | Intel VA-API | `intel-media-driver` for all Intel GPUs | add `libva-intel-driver` for ids before Broadwell (needs an id table) |
| Q-C | Hybrid GPUs | union of the packages, no PRIME setup | only the first GPU |
| Q-D | Greeter options | `--time --cmd start-hyprland`, no `--remember` | `--remember --remember-session` (cache directory comes from the package's `tmpfiles.d`; not yet tested) |
| Q-E | `nvidia-open` on a non-`linux` kernel | DKMS variant with headers | refuse and say so in the summary |
| Q-F | Nvidia id boundary | `>= 0x1e00` from a `pci.ids` sample table | read the generation from `lspci -k`/nouveau code names (adds a dependency) |
