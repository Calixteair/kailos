---
spec: SPEC-0009
status: approved        # draft | approved (gate 2, maintainer only)
updated: 2026-12-28
---

# Plan — SPEC-0009

Merge order of lot 3: SPEC-0007, SPEC-0011, SPEC-0008, **SPEC-0009**, then SPEC-0010 and SPEC-0012 as one batch. The ISO scenario `lab/scenarios/install.toml` and the guest tests `lab/tests-iso/install.bats` are owned by the SPEC-0008 plan; this plan only names the cases it needs there. The end-to-end scenario `lab/scenarios/install.toml` and the end-to-end cases of `lab/tests-iso/install.bats` are a last batch, after SPEC-0010 and SPEC-0012, owned by the second batch of the SPEC-0008 plan.

## Design

### Facts checked on 2026-12-28 (C-4)
Verified against upstream sources read that day: Arch release 2026.12.01 ships `archinstall 4.5-1`, `pacman 7.1`, `python 3.14`, `cryptsetup`, `btrfs-progs`, `openssl`, `amd-ucode`, `intel-ucode`, and no `gum`, `snapper` or `limine` (ISO package list). archinstall 4.5 (`extra`, master sources):
- `--config`, `--creds`, `--silent` (ignored without a config), `--dry-run` (writes a configuration and exits). The creds file is merged into the configuration (`encryption_password`, `users`, `root_enc_password`). With `--config` and no `--silent` the menu opens pre-filled.
- `disk_config` takes explicit partitions (`obj_id`, `start`, `size`, `fs_type`, `mountpoint`, `btrfs` subvolumes `@ @home @log @pkg`, `mount_options`); `disk_encryption` (`encryption_type: luks`, `partitions: [obj_id]`) sits inside `disk_config`; `btrfs_options.snapshot_config.type = "Snapper"` only counts when the default `@` subvolume exists.
- Traps: devices are looked up by canonical path (`/dev/vda`), so a `/dev/disk/by-id/...` path is silently skipped; encryption is silently dropped without `encryption_password`; a user without a valid password is silently skipped.
- Order in `guided.py`: base install, zram (`swap: {enabled, algorithm}`), bootloader (`bootloader_config.bootloader = "Limine"`), `packages`, snapper setup (configs `root` and `home`, enables `snapper-timeline.timer` and `snapper-cleanup.timer`), `custom_commands` (each written to a script and run with `arch-chroot -S`, no systemd running), then `genfstab`. `pacstrap -C /etc/pacman.conf -K` uses the live `pacman.conf` and starts the target with an empty keyring; the live `pacman.conf` is copied to the target after the base install. Microcode is skipped in a VM; mkinitcpio's default hooks include `microcode`. The final menu of a non-silent run offers Reboot, which runs `reboot` directly. `--debug` writes credentials to the log, and `custom_commands` text is logged to `/var/log/archinstall`, which is copied to the target: no secret ever goes in a command.
- `snap-pac 3.0.1`: pre/post snapshots for config `root` only; its pre hook has `AbortOnFail`; `SNAP_PAC_SKIP=y` skips it for one command.
Not verified: a full archinstall 4.5 JSON for this layout (first task: generate it in the lab and keep it as the golden file); exact archiso mount names (`/run/archiso` assumed, lab checks it); `arch-chroot -S` network behaviour (AC-12 in the lab); that `/etc/vconsole.conf` is where archinstall 4.5 writes `KEYMAP` (read in the lab).

### Trust and installation on the live ISO (AC-1, AC-2, AC-3)
The block lives in `installer/live/trust-block.sh` (a plain script, `set -euo pipefail`, shellcheck clean) and `docs/install.md` contains it verbatim between `<!-- kailos-trust:start -->` and `<!-- kailos-trust:end -->` (`tests/ci/install-docs.bats` diffs the two: `docs/` is not mounted in the package-test container). Only two lines are meant to change: `FPR=<40 hex>` and `SERVER=<url>` (default: the GitHub release `repo` of `installer/repo-setup.sh`). The block: validate `FPR` (`^[0-9A-F]{40}$`) and `SERVER` (the `validate_server` rules of `repo-setup.sh`: a URL, no whitespace, control character or `$`); fetch `"$SERVER/kailos.asc"` (a release asset, so the key and the packages come from one place; `publish.sh` generates `kailos.asc` from the committed `kailos.gpg` and checks its fingerprint against `kailos-trusted` before upload) with `curl -fsSL` into a root-owned temporary directory; `gpg --show-keys --with-colons` must show exactly one `pub` line and `FPR` as its fingerprint, else exit before any import (AC-1); `pacman-key --add`, `pacman-key --lsign-key "$FPR"`; write `/etc/pacman.d/kailos.conf` (`SigLevel = Required TrustedOnly`) and one `Include` line, the same two writes as `repo-setup.sh` (a test compares the effective `pacman-conf --repo kailos`); `pacman -Sy --noconfirm kailos-live`. That line is the single exception to the rule "no `-Sy` without `u` under `installer/`" (SPEC-0012 AC-6): that file, that exact line, package `kailos-live` only; `tests/ci/installer-rules.bats` allows it by exact match and fails on any other `-Sy` anywhere in `installer/`. The package has `depends=()` and a test refuses any dependency, because `-Sy` also refreshes the other databases (AC-3). The bench substitutes the `FPR=` and `SERVER=` lines only, and its server also serves the test key as `kailos.asc` (`build.sh` test mode writes it next to `test-key.asc`).
**Fingerprint in the launcher (AC-2).** `KAILOS_KEY_FPR` is a literal in `installer/live/kailos-live`. `tools/pkg/build.sh` in test mode stamps the test fingerprint into the staged copy for `kailos-live` only (`kailos-keyring` stays built from the committed files); `--release` mode refuses to build unless the literal equals `kailos-trusted`, and `tools/pkg/publish.sh` re-checks the package it uploads. The shipped launcher has no override. `tests/ci/key-fingerprint.bats` (in `just ci-local`) compares `kailos-trusted`, `FPR=` in the block, the literal in the launcher source and, when `gpg` exists, the primary fingerprint of `kailos.gpg`; a change to any of them is merged by the maintainer only (ADR-0085).

### The launcher (AC-4 to AC-9, AC-14)
Layout: `installer/live/kailos-live`, `installer/live/lib/{kv,facts,checks,prompt,config,verify}.sh`, `installer/live/checks.tbl` (data: check name to message id), `installer/live/messages.{en,fr}.tsv` (from `kailos msg --export`, SPEC-0007). `lmsg id [k=v]...` substitutes `{ $k }` by Bash expansion, no `eval`; ids held in data files are declared to the SPEC-0007 usage scan, and `lmsg "$var"` appears only in the wrapper functions that scan lists. Packaged by `packaging/kailos-live/PKGBUILD` (`arch=(any)`, `depends=()`): `/usr/bin/kailos-live` and `/usr/share/kailos/live/` (C-27 as amended: a file named for kailOS, in a directory kailOS owns).
- **Facts once, checks pure.** `facts_gather` prints `key=value`; `checks_failed <facts` prints the failed ids. Live: `/run/archiso` and `archinstall` on `PATH`. UEFI: `/sys/firmware/efi/fw_platform_size` is `64`. Network: HTTP `HEAD` on the first `core` mirror and on the `[kailos]` server. Version: `pacman -Q archinstall`, range `>= 4.0, < 5.0`, one variable. Boot medium: ancestors (`lsblk -s`) of the source of `/run/archiso/bootmnt`, plus any disk with the label named in `/proc/cmdline` (copy-to-RAM unmounts the medium). Mounted: a partition mounted or used as swap. No option bypasses `checks_failed`.
- **Disk validation.** The chosen path must be a direct child of `/dev/disk/by-id/` (no `..`, no second slash), and after `readlink -f` it must exist with `lsblk -dno TYPE` equal to `disk`; the canonical path is what goes into the configuration, resolved again just before writing it.
- **Screens, one each:** language (`en`, `fr`; default from `LANG`); **keyboard layout** (default from the language, a name from `localectl list-keymaps`, applied at once with `loadkeys` and written to the archinstall `locale_config`); disk; erase confirmation; encryption (default yes; `no` prints `live-encrypt-off-warning` once, AC-6); passphrase (twice, `read -rs`, at least 8 characters, no control characters). The erase word is `lmsg live-erase-word`: it must match `^[a-z]+$`, never be empty and never equal the message id; the comparison is quoted and exact; the parity test checks one valid word per language. Then archinstall opens pre-filled (`--config`, `--creds`).
- **`--answers FILE`** (strict `kv.sh`: `key = value`, unknown or duplicate key an error, no `eval`): `language`, `keyboard`, `disk`, `erase`, `encrypt`, `passphrase-file`, `user`, `user-password-file`; optional `hostname`, `timezone`. A missing or invalid field stops before archinstall and names it; a disk outside `/dev/disk/by-id/` is invalid (AC-8). archinstall runs with `--silent`. Password hashes come from `openssl passwd -6 -stdin`; the file holds file names, never secrets.
- **`--dry-run`** prints the generated configuration (no secret by construction) and `creds: not shown`; nothing remains on disk (AC-9).
- **Secrets (AC-14).** The creds file is written in `mktemp -d /dev/shm/kailos-live.XXXXXX` (checked as `tmpfs`), mode 0600, removed by a trap on exit, `INT` and `TERM`. JSON is built in Bash with an escaping function (control characters refused beforehand) and parsed back by `jq` in the test container (python is absent there). No log file, no `--debug`, no `set -x`. No `custom_commands` entry contains a passphrase, password or hash.
- **Generated configuration** (golden file `packaging/tests/fixtures/live-config.golden.json`): 1 GiB ESP FAT32 at `/boot`, the rest btrfs with the four default subvolumes and `compress=zstd`; `disk_encryption` only when chosen; Limine, `uki` false; `snapshot_config.type = "Snapper"`; `swap: {enabled: true, algorithm: "zstd"}`; `kernels: ["linux"]`; `packages: ["snap-pac"]` plus the microcode package of the host CPU when `systemd-detect-virt` says it is no VM (pure `microcode_for <vendor_id>`: `GenuineIntel` gives `intel-ucode`, `AuthenticAMD` gives `amd-ucode`, else none; `--needed` makes the duplicate with archinstall harmless, AC-11).
- **`custom_commands`** (independent scripts, `set -euo pipefail`, no test hook: SPEC-0008 injects access from the live system): (1) root-only snapper: `snapper --no-dbus -c home delete-config`, `TIMELINE_CREATE="no"` in `/etc/snapper/configs/root`, `systemctl disable snapper-timeline.timer` (AC-10); (2) write `/etc/pacman.d/kailos.conf` from the live `pacman-conf --repo kailos Server` (validated and single-quoted) and add the `Include` line if the persisted `pacman.conf` lacks it; (3) add the key exported from the live keyring (`gpg --homedir /etc/pacman.d/gnupg --armor --export "$FPR"`, base64), abort unless it has one `pub` and the fingerprint equals `KAILOS_KEY_FPR`, then `pacman-key --lsign-key`; (4) `SNAP_PAC_SKIP=y pacman -Syu --noconfirm --needed kailos-keyring kailos-installer` (a full upgrade); (5) last, create `/var/lib/kailos/install/prepared`, root-owned 0644, containing the single line `encrypt = yes` or `encrypt = no` (the strict `key = value` format, what the launcher chose; the key is mandatory, and the installer treats a missing or malformed marker as a refusal). The login hook is shipped by `kailos-installer`, gated on that marker (SPEC-0010 plan).
- **After archinstall (AC-7).** The launcher checks archinstall's exit code, `/mnt/var/lib/kailos/install/prepared`, `verify_luks` (`findmnt -no SOURCE /mnt` then `lsblk` text: a `crypt` device over a partition that satisfies `cryptsetup isLuks`; unmounted counts as failed) and the keyboard (`KEYMAP` in `/mnt/etc/vconsole.conf` equals the chosen layout, because a different boot layout can lock the user out). Only when all pass does it print the reboot instruction. archinstall's interactive final menu can reboot on its own and skips these checks; the launcher cannot intercept it. Second line of defence: the installer stops at AC-16 of SPEC-0010 when the marker says `encrypt = yes` and the root is not on an encrypted device, and the documentation tells users to choose Exit in that menu.

## Files touched
| Path | Change | Notes |
|---|---|---|
| `installer/live/{kailos-live,trust-block.sh,checks.tbl}`, `installer/live/lib/*.sh` | new | launcher, plain Bash |
| `installer/live/messages.{en,fr}.tsv` | new | generated (SPEC-0007 plan) |
| `packaging/kailos-live/PKGBUILD` | new | `arch=(any)`, `depends=()` |
| `tools/pkg/test.sh`, `lab/scenarios/packages.toml` | edit | install `jq` in the package-test container and VM lane |
| `tests/i18n/dynamic-wrappers.txt` | edit | wrappers of `lmsg` that take a variable id; after SPEC-0007 merges |
| `tests/ci/install-docs.bats` | new | the documented block equals `trust-block.sh` |
| `tools/pkg/build.sh`, `tools/pkg/publish.sh` | edit | build `kailos-live`; test-mode fingerprint stamp and `kailos.asc`; `--release` package list and fingerprint check; generate and publish `kailos.asc` (fingerprint checked against `kailos-trusted`) |
| `packaging/tests/build.bats` | edit | the exact set of built packages (assertion updated for the new packages) |
| `packaging/tests/install.bats` | edit | allowed file locations: `/usr/share/kailos/live/` added (C-27 as amended) |
| `docs/install.md`, `README.md`, `docs/architecture/install.md` | new, edit | trust block verbatim; flow |
| `locale/{en,fr}/live.ftl` | new | `live-*` messages |
| `packaging/tests/live-{trust,package,checks,prompts,answers,config,verify,secrets}.bats`, `packaging/tests/fixtures/live-*` | new | test container only |
| `tests/ci/key-fingerprint.bats` | new | `just ci-local` |
| `CHANGELOG.md` | edit | |

## Decisions to record
- ADR-0091: the generated archinstall configuration (explicit ESP + btrfs layout, disk resolved from `by-id`, snapper reduced to root in `custom_commands`, key exported from the live keyring, `encrypt = ` in the marker written last, key fetched from the GitHub release asset `kailos.asc` (still GitHub: ADR-0085's anchor is unchanged), keyboard checked after install).
- ADR-0085, ADR-0086, ADR-0087 stand.

## Risks
| Risk | Mitigation |
|---|---|
| archinstall 4.x changes its JSON or menu | version range checked at start; golden file regenerated per ISO; the lab ISO lane runs the real thing |
| Silent rejection of part of the configuration | the post-install checks (LUKS, keyboard, marker) fail the run; the lab asserts the result |
| User picks Reboot in archinstall's menu | AC-16 of SPEC-0010 at first login; documentation |
| Passphrase typed in another layout than boot | dedicated keyboard screen, `loadkeys`, `vconsole` check after install |
| `/boot` is the FAT ESP: kernels are not in snapshots | accepted; later bootable-snapshot spec (ADR-0036) |
| Key and fingerprint changed together in the repository | ADR-0085 accepts it; maintainer-only merge |
| Chroot network or target `pacman -Syu` fails | archinstall reports it; no marker is written |

## Verification
| Criterion | Kind | Verification |
|---|---|---|
| AC-1 | bats (container) | `packaging/tests/live-trust.bats` — `trust-block.sh` with a swapped key, a key with two `pub` lines and a bad `FPR` or `SERVER` exits non-zero, `pacman.conf` and keyring unchanged; right key adds `[kailos]`; `tests/ci/install-docs.bats` — `docs/install.md` holds the block verbatim |
| AC-2 | bats (CI) | `tests/ci/key-fingerprint.bats` — four sources equal, a planted mismatch fails, test mode stamps only `kailos-live`, `--release` refuses a launcher literal different from `kailos-trusted` |
| AC-3 | bats (container) | `packaging/tests/live-package.bats` — `pacman -Sp --print-format %n kailos-live` lists only itself; `.PKGINFO` has no `depend`, `arch = any`; files only under `/usr/bin` and `/usr/share/kailos/live/` |
| AC-4 | bats (container) | `packaging/tests/live-checks.bats` — facts matrix (BIOS, no network, version 3.9 and 5.0, disk mounted, boot, absent, not a `disk`) each stops before any prompt |
| AC-5 | bats (container) | `packaging/tests/live-prompts.bats` — piped stdin, `lmsg` redefined: six screens in order (language, keyboard, disk, erase, encryption, passphrase), one id each, before the archinstall stub runs |
| AC-6 | bats (container) | `packaging/tests/live-prompts.bats` — encryption off warns once, no `disk_encryption` in the configuration |
| AC-7 | bats (container) + VM | `packaging/tests/live-verify.bats` — crypt root passes, plain root, unmounted root, non-zero archinstall exit, missing marker, wrong `KEYMAP` fail; `lab/tests-iso/install.bats` case "root is on LUKS" (SPEC-0008) |
| AC-8 | bats (container) | `packaging/tests/live-answers.bats` — a complete file runs the archinstall stub with `--silent --config --creds`, stdin closed; each missing or invalid field, `/dev/sda`, a nested or `..` path stop and name the field |
| AC-9 | bats (container) | `packaging/tests/live-answers.bats` — `--dry-run` prints the golden JSON, no secret, no archinstall call, no file left |
| AC-10 | VM + bats | `lab/tests-iso/install.bats` cases "boots with Limine on btrfs", "snapper has only the root config and no timeline timer", "a pacman transaction gets a pre and post snapshot"; `packaging/tests/live-config.bats` golden keys |
| AC-11 | VM + bats | `packaging/tests/live-config.bats` — `microcode_for` fixtures, none in a VM; `lab/tests-iso/install.bats` case "zram0 is active" |
| AC-12 | VM + bats | `lab/tests-iso/install.bats` case "kailos repository and key are trusted without TrustAll" (`pacman-conf --repo kailos`, `pacman-key --list-keys` of the test fingerprint); `live-config.bats` — command text |
| AC-13 | bats + VM | `packaging/tests/login-hook.bats` (SPEC-0010 plan); `lab/tests-iso/install.bats` case "prepared is root-owned and the installer starts at console login" (the console-login step of the SPEC-0008 scenario) |
| AC-14 | bats (container) | `packaging/tests/live-secrets.bats` — canary passphrase and password absent from stdout, stderr, the golden output, `custom_commands`, every file under the temporary root and the creds directory after exit; shipped files hold no account or disk; `lab/tests-iso/install.bats` case "the canary passphrase is in no log or file of the installed system" (end-to-end batch of SPEC-0008) |

## Choices to confirm at gate 2
| # | Choice | Recommended | Alternative |
|---|---|---|---|
| Q-A | Key in the target | export from the live keyring, check the fingerprint, `lsign` | none (pacstrap starts with an empty keyring) |
| Q-B | Snapper trim | `custom_commands` after archinstall's option | create the `root` config ourselves |
| Q-C | Minimum passphrase | 8 characters, typed twice | no minimum |
| Q-D | Keyboard mismatch after the menu | fail the run with a clear message | warn only |
| Q-E | Account in answers | `user` and `user-password-file`, hash by `openssl` | pass-through archinstall creds file |
| Q-F | Release asset for the key | `kailos.asc` next to the packages | raw file from the repository (ruled out by the maintainer) |
