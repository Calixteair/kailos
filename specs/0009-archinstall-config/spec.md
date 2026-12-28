---
id: SPEC-0009
title: Live launcher and archinstall configuration
status: planned
tier: T2
author: calixteair
created: 2026-12-28
updated: 2026-12-28
adrs: [ADR-0004, ADR-0012, ADR-0014, ADR-0021, ADR-0036, ADR-0037, ADR-0062, ADR-0085, ADR-0086]
supersedes: null
superseded_by: null
---

# SPEC-0009 — Live launcher and archinstall configuration

## Problem
kailOS installs on top of Arch: `archinstall` first, then the kailOS installer (ADR-0012). The base has fixed requirements: btrfs with snapper (ADR-0021), Limine (ADR-0036), LUKS on by default (ADR-0037). archinstall keeps file system, encryption and snapshots in its disk section, which needs a chosen disk: a static file cannot impose them. Nothing yet brings kailOS onto the live ISO with a verified key.

## For whom
- End users: one documented path from the Arch ISO to a system where the kailOS installer starts.
- Lot 3 and lot 6: the same path replayed in the VM bench.

## Scope
- In: the documented commands that trust the kailOS key on the live ISO (ADR-0085) and install the live launcher from `[kailos]`.
- In: the live launcher, plain Bash with no dependency outside the Arch ISO: language, disk, erase confirmation, encryption and its passphrase, then the archinstall menu pre-filled for the rest (ADR-0086); `--answers` and `--dry-run`.
- In: btrfs with snapper for the root, snapshots around every pacman transaction, microcode and zram; the installed system set up to start the kailOS installer.

## Out of scope
- Snapshot entries in the Limine menu (`limine-snapper-sync`, AUR only): a later spec, with an ADR on rebuilding AUR packages in `[kailos]` (2026-12-28).
- The kailOS installer: SPEC-0010. Dual boot, kailOS ISO, Secure Boot: later specs, P4.

## Acceptance criteria
- **AC-1** — IF the key fetched from GitHub does not have the full fingerprint written in the documented commands, THEN THE commands SHALL stop before adding `[kailos]` or writing to any disk.
- **AC-2** — IF the fingerprint in the documented commands or in the launcher differs from the one in `kailos-keyring`, THEN `just ci-local` SHALL fail; test builds stamp the test fingerprint into test packages, and the documented commands take only the fingerprint and the repository address from the bench; the shipped launcher has no override.
- **AC-3** — THE live launcher package SHALL install on the live ISO without upgrading or installing any other package.
- **AC-4** — IF the launcher does not run on the Arch live ISO booted in UEFI mode with network and an archinstall version in the tested range, or if the target disk is the boot medium, mounted or absent, THEN IT SHALL stop before any question or change; no option bypasses this check.
- **AC-5** — WHEN the launcher runs, IT SHALL ask, one per screen, the language, the keyboard layout (default from the language, applied at once and kept for boot), the target disk, an erase confirmation typed in full and the encryption choice (on by default) with its passphrase, before starting archinstall.
- **AC-6** — WHERE the user turns encryption off, THE launcher SHALL show a one-line warning and continue unencrypted.
- **AC-7** — IF encryption was chosen and the installed root is not inside LUKS, THEN THE launcher SHALL report the install as failed.
- **AC-8** — WHEN started with `--answers FILE`, THE launcher SHALL ask nothing and run archinstall without its menu; IF a field is missing or invalid, or the disk is not named by a stable identifier, THEN it SHALL stop before archinstall and name the field.
- **AC-9** — WHERE `--dry-run` is given, THE launcher SHALL print the archinstall configuration it would use, without any secret, and change nothing.
- **AC-10** — WHEN archinstall ends, THE installed system SHALL boot with Limine, its root on btrfs, and snapper SHALL snapshot the root before and after every pacman transaction (root only, no timeline snapshots).
- **AC-11** — WHEN archinstall ends, THE installed system SHALL have zram active and, on real hardware, the microcode package of its CPU vendor in its package list; the microcode choice is checkable without the hardware.
- **AC-12** — WHEN archinstall ends, THE installed system SHALL have `[kailos]` set up through an `Include` line, `kailos-keyring` installed and its key trusted by the same fingerprint, without `SigLevel = TrustAll` (C-27, SPEC-0003).
- **AC-13** — WHEN archinstall ends, THE installed system SHALL carry a root-owned marker saying it was prepared for the kailOS installer; WHILE the kailOS installer has not finished, THE installed system SHALL start it at each login on a local console, and never once it has finished.
- **AC-14** — THE passphrase and passwords SHALL never be written to a log, the generated configuration or a disk, and the launcher's files SHALL contain no account, password, host name or disk.

## Open questions
| # | Question | Answer |
|---|---|---|
| Q1 | How does kailOS reach the live ISO, and how is the key first trusted? | The documented commands fetch the key from GitHub and lock it by its full fingerprint (`pacman-key --lsign-key`), then install the launcher from `[kailos]`; trust on first use over HTTPS to github.com (ADR-0085) (2026-12-28, maintainer). |
| Q2 | When does the kailOS installer run? | At login on a local console of the installed system until it has finished; archinstall's `custom_commands` only prepare it (ADR-0086) (2026-12-28, recommended, two agent reviews). |
| Q3 | Who chooses the disk? | The launcher: language, disk, erase confirmation, encryption and passphrase (archinstall drops encryption without a passphrase); then the archinstall menu, pre-filled, for account, passwords and time zone (ADR-0086) (2026-12-28, maintainer; passphrase from the gate-1 reviews). |
| Q4 | Bootable snapshots in lot 3? | No: a separate spec after lot 3; ADR-0036 stands (2026-12-28, maintainer). |
| Q5 | Subvolumes and snapshot policy? | The archinstall default (`@`, `@home`, `@log`, `@pkg`) with its snapper option; `snap-pac` added; root only, no timeline snapshots in lot 3 (AC-10) (2026-12-28, from the agent reviews). |
| Q7 | Keyboard layout? | A dedicated screen after the language, default from it, applied at once so the passphrase is typed in the boot layout (AC-5) (2026-12-28, maintainer). |
| Q8 | How does the bench trust its test key when the shipped launcher holds the real fingerprint? | Test builds stamp the test fingerprint into a test `kailos-live` package; the shipped launcher has no override, and CI checks that the release package holds the real fingerprint (AC-2) (2026-12-28, maintainer). |
| Q6 | The launcher speaks before `gum` and `kailos` exist on the live ISO: interface and translation? | Plain Bash prompts, one question per screen, an exception to ADR-0014 recorded in ADR-0086; messages embedded and checked against the Fluent files (SPEC-0007 AC-1); the language is the first screen (2026-12-28, from the gate-1 reviews). |

## References
- Decisions: ADR-0012, ADR-0021, ADR-0036, ADR-0037, ADR-0062, ADR-0085 (first trust), ADR-0086 (launcher and first-login installer).
- Related specs: SPEC-0003 (repository setup, `kailos-keyring`), SPEC-0007, SPEC-0008, SPEC-0010.
