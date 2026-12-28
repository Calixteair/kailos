---
spec: SPEC-0008
status: approved        # draft | approved (gate 2, maintainer only)
updated: 2026-12-28
---

# Plan — SPEC-0008

## Design

### Checked against upstream on 2026-12-28 (C-4)
| Fact | Source | Result |
|---|---|---|
| Release layout | `archlinux.org/download`, `geo.mirror.pkgbuild.com/iso/latest/` | monthly; current `2026.12.01`. `iso/<version>/` holds `archlinux-<version>-x86_64.iso` (1.33 GB), its `.sig` (141 bytes, detached), `sha256sums.txt`, `b2sums.txt`; `latest/` also has the undated `archlinux-x86_64.iso`. The lab downloads the **dated** name, so a cached file is never silently another release |
| Signing key | download page | `3E80 CA1A 8B89 F69C BA57 D98A 76A5 EF90 5444 9A5C` (pierre@archlinux.org), fetched by WKD. Pinned as `lab/keys/arch-iso.asc` like `arch-boxes.asc`; the code also holds the fingerprint and a unit test compares both |
| cloud-init on the ISO | archiso `releng/packages.x86_64` (GitHub mirror); archiso MR "Add cloud-init support to releng" | `cloud-init`, `openssh`, `archinstall`, `qemu-guest-agent` are in the release ISO |
| NoCloud seed | docs.cloud-init.io | a vfat or iso9660 volume labelled `cidata`/`CIDATA`, `user-data` and `meta-data` at its root: exactly what `seed.rs` already builds |
| sshd on the ISO | releng `sshd_config.d/10-archiso.conf` | `PermitRootLogin yes`, `PasswordAuthentication yes`. **Not verified**: that `sshd.service` is enabled at boot and what the root password is (Anubis blocked the archiso pages; the wiki page was unreachable). Step 0 of the work is a prototype boot; the fallback is a cloud-init `runcmd: systemctl start sshd` |
| Typing a LUKS passphrase | `qmp.rs` | `type_text` and `send_keys` (QMP `send-key`) exist; Enter is `key enter`. When the prompt appears is **not** verified: prototype too |

### ISO cache (AC-1, AC-2, AC-10)
`iso.rs`: `[iso] release = "latest" | "2026.12.01"` in `lab.toml`, `keep = 2`. For `latest`, read `iso/latest/sha256sums.txt` to learn the version, **validate it against `^[0-9]{4}\.[0-9]{2}\.[0-9]{2}$` before it enters any URL, path or prune decision** (a pinned `release` and every cached file name get the same check; test `iso.rs::version_with_dotdot_is_refused`), then fetch `iso/<version>/` (ISO, `.sig`, `sha256sums.txt`) as `*.part` under `/data/iso/`. SHA256 and `gpgv` against `arch-iso.asc` run before the rename; any failure deletes the files and exits 125 before a VM exists. The mirror gives integrity only; authenticity is the pinned key. Offline (the index request fails): the newest cached ISO is used after both checks run again; none cached is an error naming `just lab iso fetch`. `image_check`/`image.rs` verification is generalised (`verify_artifact(path, key)`) rather than copied. Prune keeps the `keep` newest and any ISO a VM's `meta.json` names. New commands: `iso fetch|ls`. The ISO cache sits in `/data/iso/`, **excluded from `disk_usage`** (spec Q3) and capped by `keep`.

### VM kind "blank disk + ISO" (AC-1, AC-4, AC-9)
`Meta` gains serde-default fields `kind` (`cloud` | `iso`), `iso`, `attach_iso`, `ssh_key`, `disk_gb`, so existing VMs still load. An `iso` VM has no ready image: `qemu-img create -f qcow2 disk.qcow2 <disk>` (no backing file), a copy of the OVMF vars, a per-VM throwaway SSH key (`ssh-keygen`, in the VM directory, removed by `rm`), and a cidata seed holding user `lab` (key, NOPASSWD sudo) and, if needed, `systemctl enable --now sshd`. `guest.rs` takes the key from `Meta` (default: the shared key). QEMU: ISO as `ide-cd` with `bootindex=1`, system disk as `virtio-blk-pci,serial=kailosdisk,bootindex=2` (stable name `/dev/disk/by-id/virtio-kailosdisk` for the launcher answers, SPEC-0009 AC-8), seed as a second cdrom; `-display none` and user-net on `127.0.0.1` unchanged. **Whitelist guard (AC-9)**: `launch_args` accepts a `file=` only if its canonical path is under the data root or is the OVMF code file; anything else (a `/dev/` node included) is an error, tested with a block device path and a symlink to one. The ISO is attached `readonly=on`. Reboot without ISO: the scenario step `reboot = "disk"` clears `attach_iso` in `meta.json`, stops, starts; the NVRAM copy persists, so the Limine entry or the removable-path fallback boots.

### Limits (SPEC-0005 AC-17, spec Q3): estimate, no amendment
Estimate, to be measured at the end of the first green run and written in `docs/architecture/lab.md`: allocated size of a 20 GiB virtual disk after the full scenario is 5 to 7 GiB (base system with btrfs and snapshots about 3, Hyprland and Mesa about 1.5, LUKS formatting writes little). Volume at install time: base 0.6 + ready 1.6 + ISO VM at most 8 = about 10 GiB of the 15. The RAM of the ISO VM is 4096 MB (live ISO runs from RAM): exactly the per-VM limit. So the limits fit and AC-17 stays as is. The reserve for a new VM (`NEW_VM_RESERVE_BYTES`, 3 GiB) becomes 8 GiB for `iso` VMs. Two `--keep` ISO VMs would be refused naming `disk_gb`, which is wanted. If the measure exceeds 8 GiB, AC-17 is amended in the same PR.

### Reaching the systems (AC-3, AC-5, AC-6)
- **Live**: SSH as `lab` with the per-VM key (same `exec`, `push`, `wait`).
- **Repository** (`repo_server.rs`): `[vm] repo = "out/repo"` makes `kailos-lab run` serve that directory for the life of the run (a thread of the run process: no orphan). It binds `127.0.0.1:0` inside the container; the guest reaches it at `http://10.0.2.2:<port>/` and the port is substituted as `{repo_url}` in `exec` and `push` arguments. Rules: GET only; the request path is canonicalised and must stay under the canonical root (`/repo/out` only); regular files only; no directory listing. Tests: `repo_server.rs::tests::dotdot_refused`, `symlink_outside_root_refused`, `non_get_refused`, `directory_not_listed`. `lab.md` notes that slirp without `restrict` already exposes the container loopback to guests through 10.0.2.2, so this adds no new reach, only a read-only service; SPEC-0005 AC-12 holds.
- **Trust through test packages** (maintainer decision 2026-12-28): the shipped launcher has no override. A test build stamps the test fingerprint into a test `kailos-live` (`kailos-keyring` is built from the committed files, unstamped), built into `out/repo` by `tools/pkg/build.sh`; the test repository publishes its public key as `kailos.asc`, so the documented trust commands (`curl "$SERVER/kailos.asc"`, fingerprint check, `pacman-key`) run unchanged with `SERVER={repo_url}`. CI checks that the release package holds the real fingerprint (SPEC-0009 AC-2).
- **Overlay** `lab/overlay/` (never packaged), exact files:
  - `answers/launcher.answers`: keys `language`, `keyboard`, `disk` (`/dev/disk/by-id/virtio-kailosdisk`), `erase`, `encrypt`, `passphrase-file`, `user`, `user-password-file` (the two `-file` keys name paths on the live system where the scenario pushes the credentials).
  - `answers/installer.answers`: keys `language`, `assistant`, `server`, `phone`, `modules`, `theme` (question ids of SPEC-0010).
  - `credentials/luks-passphrase` (no `e` or `c`, Limine menu keys) and `credentials/user-password` (typed at greetd, so also US-keyboard ASCII). Credentials are raw files: typed as they are, so they carry no sentinel.
  - `guest/inject.sh`, `guest/lab-hypr` (sentinel `KAILOS-LAB-OVERLAY` on the first line of every file except credentials).
  The repository address and the test fingerprint are not files: `{repo_url}` and the fingerprint read from `out/repo/test-key.asc`.
- **Installed system**: after archinstall, `inject.sh` runs on the live system: it reuses `/mnt` if mounted, else opens LUKS with the test passphrase and mounts the root; then `arch-chroot` installs `openssh` (with `SNAP_PAC_SKIP=y`, so snapper's pacman hooks add no snapshot pair), enables `sshd`, writes `/etc/sudoers.d/90-kailos-lab` (NOPASSWD for `lab`) and `lab`'s `authorized_keys`, then unmounts and closes. The shipped files are untouched.
- **Console login**: SPEC-0009 AC-13 starts the installer on tty1 at login, so besides the SSH-driven steps the scenario logs in on the console once (`type` user, Enter, password, Enter) and a screenshot shows the installer's first screen, with `pgrep -t tty1 -x kailos-install` over SSH as the proof that the hook started it, before the SSH-driven `kailos-install --answers` run.
- **Unlock** (AC-5): scenario action `unlock = "lab/overlay/credentials/luks-passphrase"`: wait `after` seconds (default 25, past Limine's menu), type the passphrase and Enter, then take screenshots two seconds apart; while the screen is unchanged the keys were lost, so type again (at most 3 times); then wait for SSH as `lab` until the step timeout.

### End-to-end scenario `lab/scenarios/install.toml` (AC-7, AC-8)
`[vm] iso = "latest"`, `disk = "20G"`, `memory = 4096`, `cpus = 4`, `repo = "out/repo"`, steps: boot live and wait SSH; trust the test key and add `[kailos]` with the documented commands (`SERVER={repo_url}`); `pacman -S kailos-live`; `kailos-live --answers`; `inject.sh`; `reboot = "disk"`; `unlock`; wait SSH; check `/var/lib/kailos/install/prepared`; console login and screenshot of the installer start; `kailos-install --answers` as `lab`; `reboot` and `unlock` again; wait `systemctl is-active greetd` and the marker `installed`; type the login at the greetd prompt with the `user-password` credential; `wait lab-hypr hyprctl version`; `shot` with `check = "not_uniform"` (QMP only, no `grim`); `report = { key = "output" }` as in `hyprland.toml`. The JSON result lists each step (`name`, `ok`); the last screenshot is saved by the existing step; the VM is removed at the end unless `--keep`. Run time is expected at 25 to 40 minutes. ISO tests live apart in `lab/tests-iso/` (`just lab-test` runs `bats -r lab/tests/` and never reaches them); `just lab-test-iso` runs them. 0008 owns `lab/tests-iso/install.bats` and `lab/scenarios/install.toml`; the other lot-3 plans name the tests they need there. Secrets (SPEC-0009 AC-14): after the run `install.bats` greps the canary passphrase and password in `/var/log/archinstall/` of the live system and of the target (the target before it is closed, from `inject.sh`'s mount) and fails on any hit.

### Overlay never packaged (AC-11)
`tools/lab/check-overlay.sh <package>...`: (1) a file of an archive (`bsdtar -tf`, then content) fails if it has the sentinel `KAILOS-LAB-OVERLAY`, a path of `lab/overlay/`, the **sha256 of any overlay file**, or the **literal content** of a credential file (the credentials have no sentinel); (2) with `--release`, also fails on `NOPASSWD`, `OPENSSH PRIVATE KEY` and any `kailos-test*` file, and checks that the launcher's literal fingerprint equals the one in `kailos-trusted` (the release job has no test key, so a test-fingerprint grep would prove nothing); (3) the source scan covers `crates/kailos` only (the `kailos-lab` tests name `lab/overlay` on purpose), `packaging/` and `installer/`. `tools/pkg/build.sh` ends with (1) on every built package, `--release` in the release job; `tests/lab/overlay.bats` runs (3) and a planted-file case inside `just test`, therefore `just ci-local`.

## Batches
- **Batch A** (third in the lot-3 merge order, after SPEC-0007 and 0011): ISO lane, cache and verification, VM kind, `reboot = "disk"`, `unlock`, repo server, overlay and `check-overlay.sh`, `lab/tests-iso/iso.bats`. Criteria AC-1 to AC-4 and AC-9 to AC-11.
- **Batch B** (last, after SPEC-0009, 0010 and 0012): `lab/scenarios/install.toml` and the end-to-end cases of `lab/tests-iso/install.bats`, including the cases 0009, 0010 and 0012 cite. Criteria AC-5 to AC-8. Merge order: 0007, 0011, 0008 batch A, 0009, 0010 and 0012, 0008 batch B.

## Files touched
| Path | Change | Notes |
|---|---|---|
| `crates/kailos-lab/src/iso.rs`, `repo_server.rs` | new | cache, verification, prune; read-only HTTP server |
| `crates/kailos-lab/src/{image,image_check,qemu,vm,vm/meta,guest,scenario,lab,cli,paths,limits,prune,config,seed}.rs` | edit | `verify_artifact`, ISO drives, `Meta` fields, per-VM key, new actions and options, `iso` commands, `disk_usage` skips `iso/`, `[iso]` config |
| `crates/kailos-lab/tests/iso.rs` | new | cache and verification |
| `crates/kailos-lab/src/repo_server.rs` tests | new | path and method rules |
| `lab/keys/arch-iso.asc`, `lab/lab.toml` | new, edit | pinned key; `[iso]` |
| `lab/scenarios/install.toml`, `lab/overlay/**` | new | end-to-end scenario, test overlay |
| `lab/tests-iso/iso.bats`, `lab/tests-iso/install.bats` | new | need KVM; outside `lab/tests/` |
| `tests/lab/overlay.bats`, `tools/lab/check-overlay.sh`, `tools/pkg/build.sh`, `justfile` | new, edit | AC-11, `lab-test-iso` |
| `tools/lab/Containerfile` | none | `xorriso`, `openssh`, `curl` already there; `gpgv` comes with `kailos-dev` |
| `lab/README.md`, `docs/architecture/lab.md`, `CHANGELOG.md` | edit | ISO lane, limits measure, repo server |

## Decisions to record
- ADR-0088: the lab's ISO lane: pinned Arch release key, throwaway per-VM SSH key, read-only repository server on the container loopback, trust through test packages, overlay injected from the live system, ISO cache outside the disk budget.
- Lot 3 merge order: SPEC-0007, 0011, 0008, 0009, then 0010 and 0012.

## Risks
| Risk | Mitigation |
|---|---|
| `sshd` not enabled or root locked on the live ISO | prototype first; cloud-init `runcmd` starts it |
| Passphrase keys lost or typed into Limine | start delay, no `e`/`c` in the passphrase, screen-change retry; measured in the prototype |
| archinstall leaves `/mnt` mounted or unmounts differently | `inject.sh` handles both and is idempotent |
| The release key is rotated | clear error naming `lab/keys/arch-iso.asc`; fingerprint cross-checked on the download page |
| A new Arch ISO breaks the scenario | `release = "2026.12.01"` pins it (AC-1) |
| `10.0.2.2` blocked or the guest clock skewed breaks signature checks | NTP on live; the repo test in `iso.bats` curls the URL first |
| Run time makes CI heavy | separate target; lot 6 decides scheduling |

## Verification
| Criterion | Kind | Verification |
|---|---|---|
| AC-1 | bats (KVM) + unit | `lab/tests-iso/iso.bats` — blank disk, UEFI shown in the serial log; `crates/kailos-lab/tests/iso.rs::latest_and_pinned_release_are_resolved`, `version_with_dotdot_is_refused` (version check before URLs and prune); repo server: `repo_server.rs::tests::dotdot_refused`, `symlink_outside_root_refused`, `non_get_refused` (AC-12 of SPEC-0005 kept) |
| AC-2 | integration test | `crates/kailos-lab/tests/iso.rs::bad_checksum_or_signature_deletes_the_iso_before_any_vm` (checksum, signature, wrong key) |
| AC-3 | bats (KVM) | `lab/tests-iso/iso.bats` — `exec` on the live system returns output and exit code 7 |
| AC-4 | bats (KVM) + unit | `lab/tests-iso/iso.bats` — after `reboot = "disk"` no cdrom in `info block`; `qemu.rs::tests::iso_is_detached_after_reboot` |
| AC-5 | bats (KVM) | `lab/tests-iso/install.bats` — `unlock` reaches SSH on an encrypted install; unit `scenario.rs::tests::unlock_retypes_while_the_screen_is_frozen` (fake bed) |
| AC-6 | bats (KVM) | `lab/tests-iso/install.bats` — `exec` as `lab` with `sudo -n true`; `pacman -Qkk kailos kailos-keyring kailos-installer` (`kailos-live` exists only on the live system) reports no altered file |
| AC-7 | bats (KVM) | `lab/tests-iso/install.bats` — `kailos-lab --json run install` twice; the `name`/`ok` lists are equal and the report has `output` |
| AC-8 | bats (KVM) | `lab/tests-iso/install.bats` — JSON steps, PNG not uniform in `out/lab/`, `ls` shows no VM |
| AC-9 | unit + bats (KVM) | `qemu.rs::tests::file_outside_data_root_or_ovmf_is_refused` (block device, symlink to one); `lab/tests-iso/iso.bats` — every `file=` of the live QEMU process is under the data root, the ISO is `readonly=on` |
| AC-10 | integration test | `crates/kailos-lab/tests/iso.rs::offline_reuses_the_cached_iso_after_verifying_it_again` (and refuses a tampered cache) |
| AC-11 | bats | `tests/lab/overlay.bats` (source scan of `crates/kailos`, `packaging/`, `installer/`; planted overlay file, planted credential and `--release` markers in a fake package must fail); `tools/pkg/build.sh` runs the package scan |

## Choices to confirm at gate 2
| # | Choice | Recommended | Alternative |
|---|---|---|---|
| Q-A | Repository for the guest | read-only HTTP server in the run process, `http://10.0.2.2` | push `out/repo` into live and installed systems and use `file://`: no network path, but archinstall's chroot needs a copy and a 300 MB push per run |
| Q-B | Reaching the installed system | `inject.sh` from the live system before the first reboot | a `custom_commands` hook in the shipped archinstall config: simpler, but puts test code in shipped files |
| Q-C | ISO freshness | `latest`, cached, `keep = 2`, pin by `release` | always pinned in `lab.toml`: reproducible, needs a manual bump each month |
| Q-D | Passphrase typing | start delay plus retry while the screen is frozen | OCR of the prompt (tesseract in the lab image, +100 MB) or `console=ttyS0` in the shipped config (rejected: changes shipped files) |
| Q-E | Disk of the ISO VM | 20 GiB virtual, 8 GiB reserved, no change to AC-17 | 30 GiB virtual and AC-17 raised to 20 GB |
| Q-F | Test user | user `lab`, so `guest.rs` keeps its user | a distinct user name, `Meta.guest_user` |
