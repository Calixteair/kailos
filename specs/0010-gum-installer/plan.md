---
spec: SPEC-0010
status: approved        # draft | approved (gate 2, maintainer only)
updated: 2026-12-28
---

# Plan — SPEC-0010

Lot 3 merge order: SPEC-0007, SPEC-0011, SPEC-0008, SPEC-0009, then **SPEC-0010 and SPEC-0012 as one batch** (they share `installer/lib/steps.sh`, `summary.sh` and the package). The ISO scenario `lab/scenarios/install.toml` and the guest tests `lab/tests-iso/install.bats` are owned by the SPEC-0008 plan; this plan names the cases it needs. The end-to-end scenario `lab/scenarios/install.toml` and the end-to-end cases of `lab/tests-iso/install.bats` are a last batch, after SPEC-0010 and SPEC-0012, owned by the second batch of the SPEC-0008 plan.

## Design

### Facts checked on 2026-12-28 (C-4)
`gum 2.0.2` is in `extra` (depends on `glibc` only); its README documents `gum choose`, `gum confirm`, `gum input`, `gum style`. `snapper 0.13.2` and `snap-pac 3.0.1` are in `extra`. archinstall 4.5 writes the Limine `limine.conf` under `/boot/EFI/arch-limine/` (UEFI) or `/boot/limine/` (BIOS) (`_add_limine_bootloader`). `kailos msg` (SPEC-0007 plan): `kailos msg <id> [-a k=v]... [--lang xx]`, exit 0, 2, 4 or 5 (table in the SPEC-0007 plan), language from `KAILOS_LANG`, then `/etc/kailos/lang`, then the locale variables. Not verified: the full `gum` 2.0 flag list (the plan uses only `choose --header --selected`, `confirm`, `input`, `style`; first task: check them with `gum --help`); `snapper` as a non-root user (every snapper call goes through `sudo`).

### Layout
```
installer/kailos-install                 -> /usr/bin/kailos-install
installer/lib/{kv,common,facts,checks,ask,summary,state,steps,snapshot,sudo}.sh   -> /usr/share/kailos/installer/lib/
installer/checks.tbl                    -> /usr/share/kailos/installer/checks.tbl  (data: check name to message id)
installer/questions/{order,<id>.q}       -> /usr/share/kailos/installer/questions/   (questions as data)
installer/profile.d/kailos-installer.sh  -> /etc/profile.d/kailos-installer.sh
installer/greetd/{kailos.conf,greetd.toml}   (SPEC-0012: drop-in and greeter configuration)
packaging/kailos-installer/PKGBUILD      depends: kailos, gum; arch any
```
Paths are the ones allowed by C-27 as amended (ADR-0087): a file named for kailOS in a directory kailOS owns or one read by a system mechanism (`/etc/profile.d`, systemd drop-ins). `kmsg id [k=v]...` wraps `kailos msg`; a non-zero exit never aborts a screen. Message ids held in data (`.q` files, the check table) are declared to the SPEC-0007 usage scan, and `kmsg "$var"` appears only in the wrappers that scan lists (`ask_*`, `check_report`).

### Flow (AC-1 to AC-9, AC-16)
1. **Preconditions** (`checks_failed`, pure on `key=value` facts; one `install-check-*` message and exit 1 before any question; no option, including `--answers` and `--dry-run`, skips them): not uid 0, and `sudo -n true` succeeds or the user is in `wheel` (no password prompt, so `--dry-run` never asks for one) (AC-2); root is `btrfs`, `/etc/conf.d/snapper` lists `root`, `limine` is installed and a `limine.conf` exists at one of the two paths (AC-1); `pacman-conf --repo kailos` exists and its server answers a `HEAD` (AC-3); `/var/lib/kailos/install/prepared` exists and `installed` does not (AC-4); when `prepared` holds `encrypt=yes`, the source of `/` (`findmnt -no SOURCE /`, bracketed subvolume suffix removed) has `lsblk -no TYPE` equal to `crypt` (AC-16). The marker has one format, the strict `key = value` (`encrypt = yes`); the key is mandatory, and a missing or malformed marker is a refusal (fail closed).
2. **Questions** are data: `installer/questions/<id>.q` with `kind = choice|yesno`, `choices = a, b`, `default` or `default-from = system-language`, `title`, `help` (message ids), `toml-key`. Lot 3: `language` (`en`, `fr`), `assistant` (`none`, `claude-code`, `opencode`), `server`, `phone` (`no`, `yes`), `modules` (`none`), `theme` (`default`). One `gum choose` per screen, default preselected, the one-line help as header (AC-5). A question with one choice is not shown and is listed in the summary (AC-6). Language default is `fr` when the system locale starts with `fr`, else `en`; the answer is exported as `KAILOS_LANG`.
3. **`kailos.toml`** (AC-14) is read through a new Rust subcommand, never parsed in Bash: `kailos config get <table.key>` (`crates/kailos/src/config.rs` and the dispatch in `main.rs`, built on the `toml` crate added by SPEC-0011, hence the merge order). Table `[install]`, one key per question id, file `$XDG_CONFIG_HOME/kailos/kailos.toml`. It prints the value (arrays one per line) or exits 1 when absent, 2 on a malformed file with the line number. The installer validates every value against the question's `choices` and never evaluates it. A question whose key is present is not asked and shows as `kept`. The file is created at the end, only when absent, by `kailos config create-install` (`create_new`, atomic, refuses an existing file; it never rewrites). Messages of the subcommand are `cli-*` ids; `--json` is not translated (C-41).
4. **Summary**: every answer, the `kept` values, the packages to add (SPEC-0012 lists, GPU included), the named steps, and for assistant, server and phone the line `install-summary-recorded-only` (AC-7, AC-15). `gum confirm`; leaving, `Ctrl-C` or no stops with nothing written, and the state directory is created only after confirmation (AC-8).
5. **`--answers FILE`**: the strict `key = value` reader (unknown or duplicate key an error); keys are the question ids; a missing key for a shown question not covered by `kailos.toml`, or a value outside `choices`, stops before any change and names the field (AC-9). The file is the confirmation (C-42); no gum, stdin may be closed.
6. **`--dry-run`**: checks, summary and the ordered step names; no state directory, no `sudo` call (AC-10).

### Steps, journal, resume, snapshots (AC-11 to AC-13)
State in `${XDG_STATE_HOME:-$HOME/.local/state}/kailos/install/` (0700, created after confirmation): `answers` (frozen, 0600), `journal` (append-only: UTC time, step, `start|ok|fail`), `steps/<name>.done`, and a `flock` lock. Ordered steps, one idempotent function each: `snapshot-before`, `system-language` (writes `/etc/kailos/lang`), `packages` (one `pacman -Syu --needed --noconfirm` transaction with the SPEC-0012 lists), `record` (creates `kailos.toml` when absent), `snapshot-after`, `finish` (SPEC-0012: enable greetd, then the root-owned `installed` marker; always last). A step writes its `.done` after success; failure or interruption (`trap` on `INT`, `TERM`) writes `fail` and exits non-zero; the next run reads the frozen answers (a different `--answers` file is ignored with a warning) and resumes at the first step without a marker (AC-12). `snapshot-*` is `snapper -c root create --type single --cleanup-algorithm number --description <text>`; the `packages` transaction is also bracketed by snap-pac.
**Privilege (AC-13).** Runs as the user. `sudo.sh` has `as_root cmd args...` = `sudo -- cmd args...` for an allowlist of exact commands (`pacman`, `snapper`, `systemctl enable`, `install -m`, `tee /etc/kailos/lang`, the `installed` marker); no `sudo bash -c`, nothing written under `/etc/sudoers.d`. A static test fails on any `sudo` outside `as_root`.

### Login hook (SPEC-0009 AC-13)
`/etc/profile.d/kailos-installer.sh` is sourced by every login shell, so it is POSIX `sh`, minimal and silent: no `set`, no `exit` (it would end the user's shell), only `if` and a function whose variables are unset or local to a subshell so none leaks; it calls the absolute `/usr/bin/kailos-install` and does `shellcheck -s sh`. It acts only when the shell is interactive (`case $-`), stdin is a terminal on `/dev/tty[0-9]*`, `SSH_CONNECTION` is empty, the user is not root, `prepared` exists and `installed` does not. It runs the installer, not `exec`, so a failed run leaves a shell.

## Files touched
| Path | Change | Notes |
|---|---|---|
| `installer/kailos-install`, `installer/lib/*.sh`, `installer/questions/*` | new | Bash |
| `installer/profile.d/kailos-installer.sh` | new | POSIX sh |
| `packaging/kailos-installer/PKGBUILD` | new | depends `kailos`, `gum`; includes the SPEC-0012 files |
| `crates/kailos/src/config.rs`, `crates/kailos/src/main.rs`, `crates/kailos/tests/config.rs` | new, edit | `config get`, `config create-install` |
| `locale/{en,fr}/install.ftl`, `locale/{en,fr}/cli.ftl` | new, edit | `install-*`; `cli-config-*` in `cli.ftl` |
| `installer/checks.tbl` | new | check table (declared `.tbl` data file, SPEC-0007 rule) |
| `tests/i18n/dynamic-wrappers.txt` | edit | wrappers `ask_*`, `check_report`; after SPEC-0007 merges |
| `packaging/tests/installer-{checks,questions,summary,run,resume,config}.bats`, `packaging/tests/login-hook.bats`, `packaging/tests/stubs/*` | new | container with stubbed `sudo`, `pacman`, `snapper`, `systemctl`, `gum` |
| `tests/ci/installer-rules.bats` | new | static rules, safe on the host |
| `packaging/tests/build.bats`, `packaging/tests/install.bats`, `tools/pkg/build.sh` | edit | package set and allowed locations for `kailos-installer` (same lines as the SPEC-0009 plan: sequential by merge order) |
| `installer/README.md`, `docs/architecture/install.md`, `CHANGELOG.md` | edit | |

## Decisions to record
- ADR-0092 (`-Sy` exception: none here, the installer uses `-Syu` only): installer state and privilege model (user-owned state, per-command `sudo` allowlist, steps with markers, `[install]` table read by `kailos config get`).
- ADR-0014 and ADR-0086 stand.

## Risks
| Risk | Mitigation |
|---|---|
| One process per message is slow | about a millisecond each (SPEC-0007 plan); measured with `kailos bench` before any claim (C-39) |
| Two `key = value` readers (launcher, installer) drift | one fixture suite runs against both |
| Crash between enabling greetd and the marker | `finish` is idempotent; the hook stays active (SPEC-0012 plan) |
| The hook is sourced by a non-Bash login shell | tested under `sh`, `bash --posix`, `zsh`; fish users are not covered in lot 3 |
| Snapshot fills a small disk | `number` cleanup; the snapshot is skipped with a warning below 5 GiB free |
| `kailos` too old for `config get` | `kailos-installer` depends on `kailos` at the same version |

## Verification
| Criterion | Kind | Verification |
|---|---|---|
| AC-1 | bats (container) | `packaging/tests/installer-checks.bats` — ext4 root, no snapper config, no Limine each stop before a question with the message id |
| AC-2 | bats (container) | `packaging/tests/installer-checks.bats` — uid 0, and a user with neither `sudo -n` nor `wheel`, stop; `--dry-run` never prompts for a password |
| AC-3 | bats (container) | `packaging/tests/installer-checks.bats` — no `[kailos]`, unreachable server |
| AC-4 | bats (container) | `packaging/tests/installer-checks.bats` — no marker, `installed` present; same with `--answers` and `--dry-run` |
| AC-5 | bats (container) | `packaging/tests/installer-questions.bats` — one `choose` per question with default and help; `LANG=fr_FR.UTF-8` gives `fr` |
| AC-6 | bats (container) | `packaging/tests/installer-questions.bats` — `theme` and `modules` never reach the gum stub, appear in the summary |
| AC-7 | bats (container) | `packaging/tests/installer-summary.bats` — answers, kept values, packages and steps shown before any `sudo` stub call |
| AC-8 | bats (container) | `packaging/tests/installer-run.bats` — confirm answered no: no `sudo` call, no state directory, home tree unchanged |
| AC-9 | bats (container) | `packaging/tests/installer-run.bats` — complete answers run to the end with stdin closed; missing or invalid field stops and names it |
| AC-10 | bats (container) | `packaging/tests/installer-run.bats` — `--dry-run` prints summary and step names, creates nothing, no `sudo` |
| AC-11 | bats + VM | `packaging/tests/installer-run.bats` — stub log: `snapshot-before`, steps, `snapshot-after` in order, journal written; `lab/tests-iso/install.bats` (end-to-end batch) case "two snapper snapshots with the kailOS description" |
| AC-12 | bats (container) | `packaging/tests/installer-resume.bats` — `packages` fails once, second run skips finished steps; `SIGINT` mid-step likewise |
| AC-13 | bats | `tests/ci/installer-rules.bats` — every `sudo` through `as_root`, allowlist only, no `/etc/sudoers.d` write; `packaging/tests/installer-run.bats` — sudoers listing unchanged by a run |
| AC-14 | bats + cargo | `crates/kailos/tests/config.rs` (get, absent, malformed with line number, `create-install` refuses an existing file); `packaging/tests/installer-config.bats` — present key skips its screen and is `kept`, a value outside `choices` is refused, the file is created at the end only when absent |
| AC-15 | bats + VM | `packaging/tests/installer-run.bats` — assistant, server, phone add no package and print `install-summary-recorded-only`; `lab/tests-iso/install.bats` (end-to-end batch) case "package list after install equals the SPEC-0012 set" |
| AC-16 | bats (container) | `packaging/tests/installer-checks.bats` — marker `encrypt = yes` with a non-`crypt` root stops before a question; `encrypt = no` with a plain root passes; a missing key, an unknown key and a malformed line each refuse (fail closed) |

## Choices to confirm at gate 2
| # | Choice | Recommended | Alternative |
|---|---|---|---|
| Q-A | Reading `kailos.toml` | Rust `kailos config get` / `create-install` (decided at review) | strict Bash subset (rejected) |
| Q-B | Container tests with stubs | installer run in the Arch container with stubbed commands | VM only (slow, covers less of AC-8 to AC-12) |
| Q-C | Different `--answers` on resume | frozen answers win, warn | refuse to resume |
| Q-D | Final snapshot | before `finish` | after (would include the marker) |
| Q-E | `sudo` check | `sudo -n true` or `wheel` | `sudo -v` (prompts, breaks `--dry-run`) |
