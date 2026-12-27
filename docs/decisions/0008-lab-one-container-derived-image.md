---
id: ADR-0008
status: accepted
date: 2026-12-27
decision-makers: calixteair
specs: [SPEC-0005]
scoping-migration: false
supersedes: null
---

# ADR-0008 — All lab VMs in one rootless container driven by kailos-lab; image derived from kailos-dev

## Context and problem statement
The installer, the core and the modules change a whole system and must never run on a developer's machine (`AGENTS.md` C-31). Testing them needs disposable QEMU/KVM virtual machines that an agent can drive without a window. Where does QEMU run, how many containers hold the VMs, and which image carries QEMU?

## Decision drivers
- The host needs only podman and access to KVM (AC-14): same QEMU version everywhere, nothing else to install.
- Global limits (VM count, memory, CPUs, disk) must protect the desktop and be enforceable (AC-17).
- Cleaning up after a crash must be one command (AC-10).
- Ordinary checks and CI must not download QEMU.

## Considered options
1. One long-lived rootless container for all VMs, driven by `kailos-lab`; its image derived from `kailos-dev` plus QEMU
2. One container per VM
3. QEMU from the host's own packages
4. QEMU installed in `kailos-dev` itself

## Decision outcome
Chosen option: **one container for all VMs, image derived from `kailos-dev`**.
- `tools/lab/run.sh` starts the container `kailos-lab` (`--device /dev/kvm`, `--memory`, `--cpus`, volume `kailos-lab-data` and three cache volumes, repository mounted read-only, no published port) and runs `kailos-lab` in it with `podman exec`. The container stops when `kailos-lab ls` shows no VM left, checked after `rm`, `run`, `smoke` and `--run`. Nothing of the lab runs on the host.
- The image `localhost/kailos-lab` is built `FROM` `kailos-dev` and adds QEMU, OVMF, xorriso, OpenSSH and curl (`tools/lab/Containerfile`).
- `kailos-lab` enforces the limits under a lock; podman enforces the memory and CPU ceiling of the whole container.

### Consequences
- Good: QEMU has the same version for everyone, and only the lab pays its size; ordinary checks and CI are unchanged.
- Good: limits are global and enforced twice; `just lab-reset` removes the container, the data volume and the cache volumes, so a crash leaves nothing behind.
- Bad: VMs are less separated from each other than with one container per VM; they share the container, its KVM device and its limits.
- Bad: a running container keeps the limits it was started with; after editing `lab/lab.toml`, run `just lab-reset` (this deletes the VMs and images).
- Bad: `tools/lab/run.sh` recomputes the `kailos-dev` tag formula of `tools/dev/run.sh` without git. Both must stay in sync, or the lab image is derived from a different image than `just image` builds.
- Bad: the official Arch images are checked against the arch-boxes signing subkey, which expires on 2027-05-28. Before then, refresh `lab/keys/arch-boxes.asc` (the primary key `1B9A 1698 4A4E 8CB4 4871  2D2A E0B7 8BF4 326C 6F8F` does not change); after that date image downloads are refused.

### Confirmation
`tests/lab/run.bats` (wrapper with a fake `podman`: no published port, read-only repository, no container or volume without KVM, only `podman` needed). `crates/kailos-lab/tests/` (`image`, `limits`, `kvm`, `scenario`, `json`) and `qemu.rs`/`qmp.rs` unit tests cover the tool without KVM. `lab/tests/*.bats`, run by `just lab-test` on a machine with KVM, cover the VM behaviour.

## Pros and cons of the options
### One container, derived image
- Good: global limits, one thing to clean, QEMU only where needed.
- Bad: weaker separation between VMs; a second image to build.

### One container per VM
- Good: stronger separation.
- Bad: limits are harder to enforce globally; more things to clean.

### QEMU from the host packages
- Good: no image to build.
- Bad: versions differ between machines; contradicts AC-14.

### QEMU in `kailos-dev`
- Good: a single image.
- Bad: every CI job downloads about 480 MB of QEMU it never uses.

## More information
Specification: `specs/0005-kailos-lab/spec.md` (Q1) and its plan (Q-A, Q-B). Architecture: `docs/architecture/lab.md`.
