---
id: SPEC-0011
title: Configuration linker
status: approved
tier: T2
author: calixteair
created: 2026-12-28
updated: 2026-12-28
adrs: [ADR-0022, ADR-0025, ADR-0031, ADR-0038]
supersedes: null
superseded_by: null
---

# SPEC-0011 — Configuration linker

## Problem
kailOS configures applications without ever writing user files (`AGENTS.md` C-13). Each `~/.config/<app>/` entry file only loads the kailOS defaults, then module fragments, then the user's overrides, last wins (ADR-0031, ADR-0038). Applications without a usable include get a generated file merged in the same order. Nothing does this yet; the core (lot 4), the installer that sets it up and every update need it.

## For whom
- End users: overrides that survive every update, and dotfiles they already had left alone.
- Core and module authors: a declared way to ship a configuration, without code.

## Scope
- In: `kailos link`, a Rust subcommand; the installer and updates call it once the core has configurations (lot 4).
- In: per-application declarations (data): include or generated merge, file locations, comment syntax, whether a missing include is tolerated.
- In: dry run, idempotence, explicit adoption of an entry file the user already had.

## Out of scope
- The configurations themselves: lot 4 (core), P2 (modules); lot 3 tests use fixture declarations.
- Format-aware merges (JSON, TOML): added with the first application that needs one.
- Themes, synchronisation, export: lot 4 and later (ADR-0053).

## Acceptance criteria
- **AC-1** — WHEN the linker runs for an application with an include that tolerates a missing file, ITS entry file SHALL load the kailOS defaults, then active module fragments, then the user's override, in that order, and load without error when the override does not exist.
- **AC-2** — WHEN the linker runs for any other application, THE linker SHALL write a generated file concatenating defaults, module fragments and existing user overrides in that order, headed by a comment saying it is generated and where to edit.
- **AC-3** — THE linker SHALL never create, change or delete anything under `~/.config/kailos/user/` or `kailos.toml`, except an adoption the user asked for (AC-5).
- **AC-4** — IF an entry or generated file exists that the linker did not write, or that it wrote and the user changed since, THEN THE linker SHALL leave it unchanged and report it as skipped.
- **AC-5** — WHEN the user asks to adopt a skipped entry or generated file, THE linker SHALL move it unchanged to the application's override location, only if nothing exists there and the file is not a symbolic link, then write the kailOS file.
- **AC-6** — WHEN the linker runs twice with no change in its inputs, THE second run SHALL write nothing; WHEN a module is deactivated or an override changes, THE next run SHALL update the entry or generated file.
- **AC-7** — WHERE `--dry-run` is given, THE linker SHALL list what it would write and write nothing.
- **AC-8** — IF a declaration is invalid or a fragment cannot be read, THEN THE linker SHALL keep the previous file, exit non-zero and name the file.
- **AC-9** — WHERE `--json` is given, THE linker SHALL print one JSON object listing the files written, kept and skipped.
- **AC-10** — IF the linker runs as root, THEN IT SHALL refuse and change nothing.
- **AC-11** — IF a declared path, once links and `..` are resolved, leaves the configuration directory of its application or points under `~/.config/kailos/user/`, THEN THE linker SHALL refuse that declaration and write nothing for it.

## Open questions
| # | Question | Answer |
|---|---|---|
| Q1 | Rust or Bash? | Rust subcommand `kailos link` (C-18, ADR-0025): shipped, called by updates, unit-testable (2026-12-28, recommended, two agent reviews). |
| Q2 | An entry file the user already had? | Left in place and reported as skipped; moved to the override location only when the user asks (AC-4, AC-5); never a copy plus `.bak` (ADR-0031) (2026-12-28, from the agent reviews). |
| Q3 | Generated merge? | Concatenation in order in lot 3; format-aware merges with the first application that needs one (2026-12-28, from the agent reviews). |

## References
- Decisions: ADR-0022, ADR-0025, ADR-0031, ADR-0038.
- Related specs: SPEC-0010 (installer), lot 4 (core configuration and the installer step that calls the linker).
