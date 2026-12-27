# kailos-lab

Disposable Arch VMs to test what must never run on your machine. Everything runs in one rootless podman container; no window opens. Design: [`docs/architecture/lab.md`](../docs/architecture/lab.md).

## Requirements
- `podman`.
- Access to `/dev/kvm` (read and write), for example through the `kvm` group or an ACL.

## First run
```sh
just lab-image          # build the kailos-lab image (and kailos-dev if missing)
just lab image update   # download, verify and prepare the Arch image
just lab smoke          # boot a VM, take a screenshot, remove it
```
The screenshot lands in `out/lab/`.

## Everyday commands
```sh
just lab new --name a           # create and start a VM
just lab exec a -- uname -a     # run a command; exits with its code
just lab shot a                 # screenshot of the virtual display
just lab key a ctrl-alt-f2      # press a key chord
just lab stop a && just lab snap save a clean
just lab start a
just lab ls
just lab rm a                   # leaves nothing behind
just lab --help                 # every command and exit code
```
Add `--json` after `lab` (`just lab --json ls`) for one JSON object.

## Scenarios
A scenario is a TOML file of ordered steps in `lab/scenarios/`; see `smoke.toml` and the format in the architecture page.
```sh
just lab run smoke              # by name, or give a file path
just lab run smoke --keep       # keep the VM afterwards
just lab run hyprland           # Hyprland session on the virtual display, screenshot saved
just lab run hyprland --no-display   # no display device: vkms fallback, screenshot taken in the guest
```
The first failed step without a fallback stops the run; its serial log and a last screenshot are kept in `out/lab/<vm>/`.

Scenario keys beyond the basic steps: `[vm] display`, step `else` (fallback), `report`, `pull`, `check = "not_uniform"`; see the architecture page. The result lists `key: value` lines such as `output: virtual-display`. The ready image is versioned: after an update of the provisioning, the next `new` rebuilds it (its root disk is 8 GiB).

## Package tests
```sh
just package-test                  # VM lane if KVM is usable, else container
just package-test --lane vm        # force a lane: vm or container
```

Arguments are passed intact, so `just lab exec a -- sh -c 'a; b'` runs both commands in the guest.

## Tests and reset
- `just lab-test` runs the KVM suites of `lab/tests/` (needs `/dev/kvm`).
- `just lab-reset` removes the container and its data volume: all VMs, images and snapshots. Run it after changing the limits in `lab/lab.toml`, which a running container does not pick up.

## Limits
`lab/lab.toml`: 3 VMs, 4096 MB and 4 CPUs each, 15 GB of disk in total. A request over a limit is refused and names it. Set `[image] date` to build the image from an Arch archive date when a weekly update breaks.

## Troubleshooting
- **Exit code 125, "/dev/kvm not found" or "no read/write access"**: enable virtualization in the firmware, load `kvm_intel` or `kvm_amd`, and add yourself to the `kvm` group (log in again) or grant an ACL with `setfacl`. The message prints the commands.
- **Image refused and deleted ("signature not accepted")**: the checksum or the signature did not match, so the download was deleted. The arch-boxes signing subkey expires on 2027-05-28: after that date, refresh `lab/keys/arch-boxes.asc` from the arch-boxes project README (primary key `1B9A 1698 4A4E 8CB4 4871  2D2A E0B7 8BF4 326C 6F8F`).
- **Something stuck**: `just lab-reset`.
