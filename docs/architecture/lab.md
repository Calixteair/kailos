# The VM test bench (`kailos-lab`)

`kailos-lab` is a development tool of the Cargo workspace (not shipped). It gives AI agents and the maintainer a clean Arch VM they can create, drive, observe and destroy from the command line, without a window. It exists because nothing that changes a whole system may run on a developer's machine, and a container cannot test a boot or a login. Specification: [SPEC-0005](../../specs/0005-kailos-lab/spec.md), extended by [SPEC-0006](../../specs/0006-lab-session-and-packages/spec.md); decision: [ADR-0008](../decisions/0008-lab-one-container-derived-image.md). The user guide is [`lab/README.md`](../../lab/README.md).

## Where things run
```mermaid
flowchart LR
  H["just lab …"] --> W["tools/lab/run.sh (host)"]
  W -->|"podman exec"| L["kailos-lab (Rust)"]
  subgraph C["container kailos-lab: /dev/kvm, memory and CPU limits"]
    L -->|"QMP socket"| Q1["qemu: vm a"]
    L -->|"SSH on loopback"| Q1
    L --> Q2["qemu: vm b"]
  end
  C --- V[("volume kailos-lab-data: images, VM disks, logs")]
  C -->|"/out"| O["out/lab/ on the host: screenshots, serial logs"]
```
- The host needs only podman and access to `/dev/kvm`. `tools/lab/run.sh` finds the repository from its own path, checks KVM, builds the image `localhost/kailos-lab` (derived from `kailos-dev`, plus QEMU, OVMF, xorriso, OpenSSH, curl), starts one long-lived container and runs `kailos-lab` in it, building the binary there from the read-only repository.
- Memory and CPU of the container are `max_vms x memory_mb + 1 GB` and `cpus` from `lab/lab.toml`, so the tests cannot slow the desktop. The container is not stopped when the last VM is removed; `just lab-reset` removes it and its volume.

## Images
| Image | What | Where |
|---|---|---|
| base | the dated official Arch cloud image; SHA256 and signature (`gpgv`, key `lab/keys/arch-boxes.asc`) checked, the download is deleted on any mismatch | `/data/images/base/` |
| ready | base + full `pacman -Syu`, lab user and SSH key, guest tools, VM marker `/etc/kailos-lab-vm`, first-boot services disabled; root disk grown to 8 GiB; read-only | `/data/images/ready/` |
| VM disk | overlay on *ready* plus a copy of the UEFI variables; the only thing a VM writes | `/data/vms/<vm>/` |

A *ready* image carries its provisioning version in its name, `ready/<date>-v<VERSION>.qcow2` (`seed::VERSION`, 3 today). An image of another version is never reused or overwritten (a VM built on it keeps its backing file) and is pruned once unused, so a change of provisioning (guest tools, marker, disk size) reaches existing hosts. The root disk is grown to 8 GiB (`ROOT_DISK_SIZE`) before provisioning: a desktop session does not fit in the 1.8 GB of the cloud image.

Refresh is lazy, not scheduled: when a VM is created and the newest *ready* image is older than `max_age_days` (7), it is rebuilt first. `kailos-lab image update` does it on demand. With `[image] date = "2026-12-01"` in `lab/lab.toml`, packages come from the Arch archive of that date and the *ready* image of that date is built once, then reused; use it when a weekly Arch update breaks. One process at a time downloads and builds (a lock; the others wait, then find the fresh image). Downloads land as `*.part` and are published only once checked; an image already in place is reused only if it passes the checks again. After a successful build, *ready* images no VM is backed by and all but the newest *base* image are deleted; a refresh that would exceed the disk limit is refused, naming the limit and the images that can be deleted. A failed build keeps its serial log in `out/lab/image-build/serial.log`. If `gpgv` refuses the signature because the signing key expired, the message names `lab/keys/arch-boxes.asc`, the file to refresh.

## Commands
`just lab <command>`; add `--json` before the command for one JSON object (`command`, `ok`, `source`, `exit_code`, `data`, `error`).

| Command | Effect |
|---|---|
| `image update` / `image ls` | refresh or list the images |
| `new [--name N] [--memory MB] [--cpus N]` | create and start a VM |
| `ls` | list the VMs |
| `start`, `stop`, `rm <vm>` | life cycle; `rm` leaves no process and no file |
| `exec <vm> -- <cmd> [args…]` | run a command in the guest; exits with the guest code (a lab failure is told apart by a marker the remote shell prints, so a guest exit code of 255 or 124 is not mistaken for one) |
| `shot <vm> [path]` | PNG of the virtual display (through QMP, no network needed); a relative path is under `out/lab/` |
| `key <vm> <keys…>` | press one key chord, for example `ctrl-alt-f2` |
| `type <vm> <text>` | type a text |
| `push <vm> <src> <dest>` | copy a file or a directory of the repository into the guest (`scp -r`: the destination must not exist, its parent must) |
| `snap save\|restore <vm> <name>`, `snap ls <vm>` | disk snapshots; the VM must be stopped. The disk and every snapshot are backed by the ready image alone, so saving after a restore keeps the whole history |
| `run <scenario> [--keep] [--no-display]` | run a scenario (a file, or a name in `lab/scenarios/`); `--no-display` forces `[vm] display = false` |
| `smoke [--keep]` | run `lab/scenarios/smoke.toml` |
| `logs <vm>` | serial log of the VM |

| Exit code | Meaning |
|---|---|
| 0 | success |
| 1 | a scenario step failed (`run`, `smoke`) |
| 125 | lab or environment error: KVM missing, limit reached, image refused |
| 126 | usage error |
| 127 | unknown VM, snapshot or scenario |

Arguments pass through `just` intact (`set positional-arguments`): `just lab exec a -- sh -c 'x; y'` runs both commands in the guest.

`exec` exits with the guest command's own code, so a guest 1 or 2 is never mistaken for a lab error. A guest code of 125 to 127 is passed as is; with `--json`, `source` is `"guest"` or `"lab"` and tells them apart.

## Scenarios
A scenario is a TOML file: options of the VM, then ordered steps. Each step has one action, an optional `name` and a `timeout` in seconds (default 60). Actions: `exec` (with `expect_code`), `wait` (retried until it succeeds), `push`, `key`, `type`, `shot`, `reboot`, `snap`.
```toml
[vm]
memory = 2048
cpus = 2

[[step]]
name = "boot"
wait = ["true"]
timeout = 240

[[step]]
name = "screenshot"
shot = "smoke"
```
The first failed or timed-out step that has no fallback stops the run and is named. The serial log and a last screenshot are saved under `out/lab/<vm>/` and their paths printed. The VM is removed unless `--keep` is given.

### Options added by SPEC-0006
| Key | Effect |
|---|---|
| `[vm] display = false` | no display device (`-vga none`); default `true`. `run --no-display` forces it |
| `else = [ …steps ]` | fallback of a step, one level (a fallback step has no `else`). When the step fails the fallback steps run and the scenario goes on; a failing fallback step stops it and is named. The step is listed with `recovered: true` |
| `report = { key, value }` or `{ key, stdout = "last_line" }` | value printed in the result (`exec` and `wait` steps); set only if the step succeeds, a later step overwrites a key |
| `pull = { src, label }` | copy a guest file to `out/lab/<vm>/<label>.png` |
| `check = "not_uniform"` | on `shot` and `pull`: fails when every pixel of the PNG is the same colour |

The result carries `data.report` (object of strings) and, per step, `recovered`, `error` (why a recovered step failed) and `fallback` (fallback steps are listed after the step they recover, with their `output`). When a step fails, the full output of its last attempt is saved to `out/lab/<vm>/step-<n>.log`, named in the error and in `data.failed_log`. The human text ends with one `key: value` line per reported key, sorted.

### Scenario `hyprland`
`lab/scenarios/hyprland.toml` checks that a Hyprland session starts. It installs `hyprland`, `foot`, `ttf-dejavu` and `grim`, writes the Lua configuration `lab/fixtures/hyprland.lua` (mode forced to 1920x1080; `preferred` gave 1280×800), logs `lab` in on tty1 whose login shell execs Hyprland, and uses the wrapper `lab-hypr` to set the session environment for `hyprctl` and `grim`. The virtual display works without a GPU (`Virtual-1`, about 2.5 minutes including the install) and the result says `output: virtual-display`.

Fallback: Hyprland aborts without any DRM device, so a headless output alone is not enough. The scenario loads the kernel module `vkms` (a software KMS device), restarts the session. A last step reports the output Hyprland actually uses from the driver of the DRM card behind its connector (both name it `Virtual-1`): `headless` for vkms (`faux_driver`), `virtual-display` otherwise. Without a display device, QMP returns a 640×384 console image, not uniform, so the scenario also captures inside the guest with `grim`, pulls the file and applies `not_uniform`. Run it with `just lab run hyprland` or `just lab run hyprland --no-display`.

### Package tests in a VM
`just package-test [--lane vm|container]` builds the packages and the test repository when `out/repo/` is missing or was built from another commit than `HEAD` (`out/repo/.source-commit`; it warns that uncommitted changes are not packaged), then picks the lane: `vm` when KVM is usable (scenario `lab/scenarios/packages.toml`, same 68 tests as the container, about 50 s), else the container with the line `package-test: KVM not usable, running in a container`. The guard in `packaging/tests/helper.bash` accepts the container marker, or the VM marker `/etc/kailos-lab-vm` holding `kailos-lab`, together with `systemd-detect-virt --vm`. The lab container mounts one checkout at `/repo`; called from another checkout, `tools/lab/run.sh` recreates it (volumes kept), so the VM always tests the tree that built the packages.

## Limits
Defaults in `lab/lab.toml`: 3 VMs, 4096 MB and 4 CPUs per VM, 15 GB of disk. The check runs under a lock, so parallel calls cannot exceed it, and the error names the limit.
- The VM count is the number of existing VMs, running or not.
- The disk limit counts the whole data volume (images, VM disks, snapshots, logs) by allocated size, not virtual size.
- A running container keeps the limits it started with: after editing `lab/lab.toml`, run `just lab-reset`.

## Security
- QEMU always runs with `-display none`: no window opens on the host.
- VM ports are forwarded on the loopback address only, and the container publishes no port.
- The repository is mounted read-only; no shared folder with the guest. Files go in with `push` and out through `out/lab/`.
- KVM is checked first, by the wrapper (before creating the container or the volume) and by `kailos-lab` (before any download or file); the error says how to enable it.

## Outputs
Screenshots and serial logs are written to `out/lab/<vm>/` on the host (ignored by git).

## Not covered
- Installer scenarios (`--answers`) and booting an ISO: lot 3.
- A VM job on GitHub Actions: lot 6. Measurements and budgets (`bench`): lots 5 and 6.
- Secure Boot, TPM, a fake Windows disk, GPU acceleration: later specs.
