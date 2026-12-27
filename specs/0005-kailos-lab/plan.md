---
spec: SPEC-0005
status: approved     # draft | approved (gate 2, maintainer only)
updated: 2026-12-27
---

# Plan — SPEC-0005

## Design

### What a trial showed (2026-12-22, throwaway scripts)
| Question | Result |
|---|---|
| QEMU with KVM in a rootless podman container | works with `--device /dev/kvm` (QEMU 11.2, access through the user's ACL on the device) |
| Official Arch cloud image under UEFI, seeded by a `cidata` disk | works; first boot 53 s, 40 s of it waiting for time synchronisation |
| Signature of the image | good, by a subkey of the arch-boxes key `1B9A 1698 4A4E 8CB4 4871 2D2A E0B7 8BF4 326C 6F8F`, published in the project's README |
| Prepared image without first-boot services | 651 MB, reachable over SSH in 13 s |
| Snapshot by disk overlay | restoring drops later changes, cold start in 13 s |
| Screenshot of the virtual display | firmware, console and desktop, 1920×1080, no window |

### One container for all VMs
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
```
- `tools/lab/run.sh` finds the repository from its own path (no `git` call), starts one long-lived container when needed, then runs `kailos-lab` in it; `kailos-lab` never runs on the host. The container stops when no VM exists any more, checked after `rm`, `run`, `smoke` and `--run`; the next call starts it again.
- Its image, `kailos-lab`, is built **from** `kailos-dev` plus QEMU, OVMF and libisoburn (+480 MB), so ordinary checks and CI do not carry QEMU (Q-A).
- Global limits are enforced twice: by the tool (AC-17) and by podman (`--memory`, `--cpus`), so tests cannot slow the desktop. The VM count limit counts every existing VM, stopped ones included (stricter than running VMs only: a stopped VM keeps its disk).
- VM ports exist only on the loopback of the container: nothing is reachable from the host's network (AC-12). The repository is mounted read-only; screenshots and logs leave through `out/lab/`.
- QEMU always runs with `-display none` (AC-11).

### Images (AC-2, AC-3, AC-15, AC-16)
1. **base**: dated cloud image, checked with its SHA256 and with `gpgv` against the arch-boxes key committed in `lab/keys/`; anything wrong deletes the download.
2. **ready**: base + full `pacman -Syu`, lab user and SSH key, guest tools, first-boot services disabled; compressed, read-only, dated. Rebuilt when older than seven days, before the next `new`; the previous one is kept until no VM uses it. With `[image] date = "2026-12-01"` in `lab/lab.toml`, packages come from the Arch archive of that date.
3. **VM disk**: overlay on *ready*, plus a copy of the UEFI variables.

The 15 GB disk limit (AC-17) counts **everything in the `kailos-lab-data` volume**: base and *ready* images (the previous *ready* kept during a refresh included), VM disks, snapshots and logs. Sizes are the real allocated size of the files, not the virtual size of the disks. A refresh that would exceed the limit is refused like a new VM, naming the limit and the images that can be removed.

### Commands
`image update|ls`, `new`, `ls`, `start`, `stop`, `rm`, `exec`, `shot`, `key`, `push` (copy a file in), `snap save|restore|ls`, `run <scenario>`, `smoke`, `logs`. `--json` everywhere (AC-18). Exit codes: 0 success, 1 failed step reported by `run`; errors of the lab itself use 125 (lab or environment error, for example KVM missing or a limit reached), 126 (usage error) and 127 (unknown VM or scenario), as podman does. `exec` returns the guest command's own code (AC-4), so the guest's 1 or 2 is never mistaken for a lab error; a guest code of 125 to 127 is still reported as is, and `--json` tells both apart (`"source": "guest"` or `"lab"`).

- **Screenshot and keys** go through QMP (`screendump`, `send-key`): they work without network or SSH (AC-5, AC-6).
- **Snapshots** are overlays taken with the VM stopped; no memory snapshot (AC-7).
- **State** of a VM is one directory; creating and removing hold a lock, so parallel calls cannot exceed the limits. `rm` kills QEMU by its pid file, then deletes the directory; orphans of a crash are found and removed by `rm` and `ls` (AC-10).
- **KVM check** first, twice: `tools/lab/run.sh` checks that `/dev/kvm` exists and is readable and writable **before** starting the container or creating the volume, then `kailos-lab` checks that QEMU can really use it, before any download or file (AC-13).

### Scenarios (AC-8, AC-9)
`lab/scenarios/<name>.toml`: options of the VM, then ordered steps, each with a name and a timeout: `exec`, `wait` (command succeeds), `push`, `key`, `type` (text typed at the console), `shot`, `reboot`, `snap`. A step may name a fallback (`else`, one level, added by SPEC-0006): when it fails, the fallback steps run and the scenario goes on; if a fallback step fails, the scenario stops there (AC-8). On failure: serial log and a last screenshot are saved, their paths printed, the VM removed unless `--keep`. `smoke` is the scenario `lab/scenarios/smoke.toml`.

### Crate
`crates/kailos-lab`, `publish = false`: `cli`, `config`, `image`, `vm`, `qemu` (command line), `qmp`, `guest` (SSH), `seed`, `snap`, `limits`, `scenario`, `report`. Synchronous code, external programs as subprocesses (`qemu`, `qemu-img`, `ssh`, `curl`, `gpgv`, `xorriso`). Dependencies: `serde`, `serde_json`, `toml`.

## Files touched
| Path | Change | Notes |
|---|---|---|
| `crates/kailos-lab/**` | new | |
| `Cargo.lock` | edit | `toml` |
| `tools/lab/Containerfile`, `tools/lab/run.sh` | new | |
| `lab/lab.toml`, `lab/keys/arch-boxes.asc`, `lab/scenarios/smoke.toml`, `lab/README.md` | new | |
| `lab/tests/*.bats` | new | need KVM: `just lab-test` |
| `tests/lab/*.bats` | new | wrapper and configuration, no KVM |
| `justfile`, `.gitignore` | edit | `lab`, `lab-test`, `lab-image`; `out/lab/` |
| `docs/architecture/lab.md`, `docs/architecture/README.md` | new, edit | diagram above |
| `docs/decisions/0008-*.md` | new | |
| `CHANGELOG.md` | edit | |

## Decisions to record
- ADR-0008: all VMs in one rootless container driven by `kailos-lab`; image derived from `kailos-dev`.

## Risks
| Risk | Mitigation |
|---|---|
| The arch-boxes signing subkey expires on 2027-05-28 | a clear message naming the key file to refresh; the primary key stays the same |
| Arch breaks between two weekly images | pinned date (AC-16); the previous *ready* image is kept |
| `/dev/kvm` not accessible to the container on another distribution | the KVM check prints the group or ACL to fix (AC-13) |
| A crash leaves QEMU or disks behind | everything lives in one container and one volume: `just lab-reset` removes both |
| CI has no KVM job before lot 6 | logic covered without KVM by unit tests (fake QMP socket, command line, limits, scenarios); `lab/tests` run by the maintainer and agents locally |

## Verification
`lab/tests/*` run with `just lab-test` on a machine with KVM.

| Criterion | Kind | Verification |
|---|---|---|
| AC-1 | bats (KVM) | `lab/tests/smoke.bats` — `smoke` exits 0, PNG saved, no VM left |
| AC-2 | integration test | `crates/kailos-lab/tests/image.rs::tampered_image_is_deleted` — wrong checksum, wrong signature, unknown key |
| AC-3 | bats (KVM) | `lab/tests/vm.bats` — checksum of the *ready* image unchanged after writes in a VM |
| AC-4 | bats (KVM) | `lab/tests/vm.bats` — output, error output and exit code 7 of a guest command |
| AC-5 | bats (KVM) | `lab/tests/display.bats` — screenshot with the guest network down |
| AC-6 | bats (KVM) | `lab/tests/display.bats` — keys typed at the console create a file in the guest |
| AC-7 | bats (KVM) | `lab/tests/snapshot.bats` — file written after the snapshot is gone |
| AC-8 | integration + bats (KVM) | `crates/kailos-lab/tests/scenario.rs::stops_at_first_failed_step`; `lab/tests/scenario.bats`; fallback cases: `scenario.rs::a_fallback_recovers_the_step_and_the_scenario_goes_on`, `fallback_steps_do_not_run_when_the_step_succeeds`, `a_failing_fallback_stops_the_scenario_and_names_itself`, `a_step_without_fallback_still_stops_the_scenario` |
| AC-9 | bats (KVM) | `lab/tests/scenario.bats` — failing and timed-out steps leave a log and a screenshot |
| AC-10 | bats (KVM) | `lab/tests/vm.bats` — no process, no file after `rm`, also after QEMU was killed |
| AC-11 | unit test | `crates/kailos-lab/src/qemu.rs::tests` — always `-display none`, never another display |
| AC-12 | unit + bats (KVM) | `qemu.rs::tests` — loopback only, no shared folder; `tests/lab/run.bats` — no published port, repository mounted read-only |
| AC-13 | integration test + bats | `crates/kailos-lab/tests/kvm.rs::missing_kvm_creates_nothing`; `tests/lab/run.bats` — without `/dev/kvm`, no container and no volume are created, the message says how to enable KVM |
| AC-14 | bats | `tests/lab/run.bats` — with a `PATH` holding only `podman` besides coreutils and `awk` (no `git`, `qemu`, `ssh`, `curl`, `gpg`, `cargo`), the wrapper works and calls nothing else |
| AC-15 | integration test | `crates/kailos-lab/tests/image.rs::old_image_is_rebuilt_first` (fake clock and builder) |
| AC-16 | integration test | `crates/kailos-lab/tests/image.rs::pinned_date_uses_the_archive` |
| AC-17 | integration test | `crates/kailos-lab/tests/limits.rs::limit_is_named` — count and disk (images and snapshots counted), concurrent calls |
| AC-18 | integration + bats (KVM) | `crates/kailos-lab/tests/json.rs`; `lab/tests/vm.bats` — each command prints one JSON object |

## Choices to confirm at gate 2
Recommended options are written into the design above; merging this plan confirms them.

| # | Choice | Recommended | Alternative |
|---|---|---|---|
| Q-A | Where QEMU is installed | an image derived from `kailos-dev`: same base and versions, only the lab pays the extra 480 MB | in `kailos-dev` itself (literal reading of spec Q1): every CI job downloads QEMU |
| Q-B | Containers | one container for all VMs: global limits, one thing to clean | one container per VM: stronger separation, limits harder to enforce |
| Q-C | Scenario format | TOML, declarative steps | bats or shell scripts driving the commands (more freedom, less readable reports) |
| Q-D | Snapshots | disk only, VM restarted in 13 s | memory snapshots: instant, but 4 GB each and fragile with UEFI |
