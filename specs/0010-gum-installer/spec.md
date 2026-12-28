---
id: SPEC-0010
title: kailOS installer
status: planned
tier: T2
author: calixteair
created: 2026-12-28
updated: 2026-12-28
adrs: [ADR-0012, ADR-0014, ADR-0015, ADR-0016, ADR-0031, ADR-0046, ADR-0086, ADR-0087]
supersedes: null
superseded_by: null
---

# SPEC-0010 — kailOS installer

## Problem
After archinstall, the kailOS installer asks the user what they want and installs it (ADR-0012, ADR-0014). Its rules are fixed: one question per screen, a default for each, nothing executed before the summary, resumable, drivable with `--answers` (`AGENTS.md` C-42). Without it there is no install to test and lots 4 to 6 have nothing to build on. This spec is the installer itself; what it installs in lot 3 is SPEC-0012.

## For whom
- End users: a short, safe install in their language.
- `kailos-lab` and CI: the same installer driven without interaction.

## Scope
- In: questions of P1 — language, AI assistant (ADR-0015), server and phone (ADR-0016), modules, theme — each declared as data, then a summary.
- In: preconditions, named steps with a journal, resume, snapshots, `--answers`, `--dry-run`.

## Out of scope
- Installed content (session, drivers, login): SPEC-0012. Themes: lot 4; modules: P2.
- Disk, account and keyboard: chosen before, in the live launcher and archinstall (SPEC-0009).
- Calling the linker (SPEC-0011): added when the core has configurations, lot 4.
- Installing on an existing Arch or CachyOS system not prepared by SPEC-0009: a later decision of the maintainer and a later spec.

## Acceptance criteria
- **AC-1** — IF the root is not btrfs with a snapper configuration, or the bootloader is not Limine, THEN THE installer SHALL stop before the first question and say why.
- **AC-2** — IF the installer runs as root or as a user who is not a sudoer, THEN IT SHALL stop before the first question and say why.
- **AC-3** — IF `[kailos]` is not set up or the network is unreachable, THEN THE installer SHALL stop before the first question and say why.
- **AC-4** — IF the system does not carry the marker set by SPEC-0009 AC-13, or carries the marker of a finished install, THEN THE installer SHALL stop before the first question and say why; no option, including `--answers`, bypasses this check.
- **AC-5** — THE installer SHALL ask one question per screen, each with a default and a one-line explanation in the selected language; the language default comes from the system.
- **AC-6** — WHERE a question has a single possible answer (theme, modules in lot 3), THE installer SHALL not show its screen and SHALL list the answer in the summary.
- **AC-7** — WHEN the user has answered, THE installer SHALL show a summary of every answer and of the packages it will add before any change.
- **AC-8** — IF the user leaves before confirming the summary, THEN THE system SHALL be unchanged outside the installer's own state in the user's home.
- **AC-9** — WHEN started with `--answers FILE`, THE installer SHALL run to the end without any question; IF an answer is missing or invalid, THEN it SHALL stop before any change and name the field.
- **AC-10** — WHERE `--dry-run` is given, THE installer SHALL print the summary and the steps it would run, and change nothing.
- **AC-11** — WHEN the summary is confirmed, THE installer SHALL take a snapshot, run named steps logged to a journal, and take a final snapshot.
- **AC-12** — IF a step fails or the installer is interrupted, THEN running it again SHALL resume at the first unfinished step without redoing finished ones.
- **AC-13** — THE installer SHALL run as the user, use `sudo` only for the exact commands that need it, and leave no sudoers rule behind.
- **AC-14** — WHERE `kailos.toml` exists, THE installer SHALL not ask the questions it answers, SHALL show its values in the summary as kept, and SHALL never write it; otherwise it SHALL create it at the end.
- **AC-15** — WHERE the user picks an AI assistant, a server or a phone, THE installer SHALL record the answer, install nothing for it, and say it is not available yet.
- **AC-16** — IF the marker of SPEC-0009 says encryption was chosen and the root is not on an encrypted device, THEN THE installer SHALL stop before the first question and say the disk is not encrypted.

## Open questions
| # | Question | Answer |
|---|---|---|
| Q1 | Assistant, server and phone answers in lot 3? | Recorded only; nothing installed now or by a later update without the user asking (C-11, ADR-0046) (AC-15) (2026-12-28, recommended, two agent reviews). |
| Q2 | Where is the installer's state? | `~/.local/state/kailos/install/` (mode 0700): answers before the summary need no `sudo`; only a root-owned "installed" marker on the system side (2026-12-28, from the agent reviews). |
| Q3 | Packaging? | A `kailos-installer` package depending on `kailos`, separate from the live launcher of SPEC-0009 (2026-12-28, recommended, two agent reviews). |
| Q4 | Does `--answers` confirm the summary, and how does `sudo` work unattended? | Yes, `--answers` is the confirmation (C-42); in the bench, passwordless `sudo` comes from the test overlay, never from the installer (2026-12-28). |
| Q5 | An existing `kailos.toml` and different answers? | The file wins and is never written; its questions are skipped (AC-14, C-13) (2026-12-28, from the gate-1 reviews). |

## References
- Decisions: ADR-0014, ADR-0015, ADR-0016, ADR-0031, ADR-0046, ADR-0086.
- Related specs: SPEC-0007, SPEC-0008, SPEC-0009, SPEC-0011, SPEC-0012.
