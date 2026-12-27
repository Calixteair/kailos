# The VM test bench (`kailos-lab`)

`kailos-lab` is a development tool of the Cargo workspace (not shipped). It gives AI agents and the maintainer a clean Arch VM they can create, drive, observe and destroy from the command line, without a window. It exists because nothing that changes a whole system may run on a developer's machine, and a container cannot test a boot or a login. Specification: [SPEC-0005](../../specs/0005-kailos-lab/spec.md); decision: [ADR-0008](../decisions/0008-lab-one-container-derived-image.md). The user guide is [`lab/README.md`](../../lab/README.md).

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
| ready | base + full `pacman -Syu`, lab user and SSH key, guest tools, first-boot services disabled; read-only | `/data/images/ready/` |
| VM disk | overlay on *ready* plus a copy of the UEFI variables; the only thing a VM writes | `/data/vms/<vm>/` |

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
| `push <vm> <src> <dest>` | copy a file of the repository into the guest |
| `snap save\|restore <vm> <name>`, `snap ls <vm>` | disk snapshots; the VM must be stopped. The disk and every snapshot are backed by the ready image alone, so saving after a restore keeps the whole history |
| `run <scenario> [--keep]` | run a scenario (a file, or a name in `lab/scenarios/`) |
| `smoke [--keep]` | run `lab/scenarios/smoke.toml` |
| `logs <vm>` | serial log of the VM |

| Exit code | Meaning |
|---|---|
| 0 | success |
| 1 | a scenario step failed (`run`, `smoke`) |
| 125 | lab or environment error: KVM missing, limit reached, image refused |
| 126 | usage error |
| 127 | unknown VM, snapshot or scenario |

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
The first failed or timed-out step stops the run and is named. The serial log and a last screenshot are saved under `out/lab/<vm>/` and their paths printed. The VM is removed unless `--keep` is given.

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
- Hyprland session and package tests in a VM: SPEC-0006.
- Installer scenarios (`--answers`) and booting an ISO: lot 3.
- A VM job on GitHub Actions: lot 6. Measurements and budgets (`bench`): lots 5 and 6.
- Secure Boot, TPM, a fake Windows disk, GPU acceleration: later specs.
