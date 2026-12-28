---
id: SPEC-0007
title: Translated messages for the CLI and the scripts
status: implemented
tier: T2
author: calixteair
created: 2026-12-28
updated: 2026-12-28
adrs: [ADR-0035, ADR-0043, ADR-0083, ADR-0089]
supersedes: null
superseded_by: null
---

# SPEC-0007 — Translated messages for the CLI and the scripts

## Problem
Every user-facing string must go through Fluent, in English and French (`AGENTS.md` C-41, ADR-0035, ADR-0043). Nothing provides it yet: `kailos` prints only its version, and the installer (lot 3, Bash) is the first program that speaks to the user. Rust and Bash must read the same message files, or the two translations drift.

## For whom
- End users: the installer and the CLI in their language.
- Contributors and module authors: one way to add a message, checked by CI.

## Scope
- In: Fluent message files (English, French) shipped by the `kailos` package; message lookup for the Rust binaries and for Bash scripts, through the `kailos` binary.
- In: language selection from the locale or from an explicit setting, with English as fallback.
- In: a check that both languages define the same messages and that every message used by the code exists.

## Out of scope
- Languages other than English and French: contributions later.
- Module messages: same mechanism when modules arrive (P2).
- Machine-readable output (`--json`, bare `--version`): never translated (C-41, ADR-0083).

## Acceptance criteria
- **AC-1** — THE `kailos` package SHALL ship the English and French message files in one location read by both Rust and Bash; IF the messages embedded in the live launcher (SPEC-0009) differ from those files, THEN `just ci-local` SHALL fail.
- **AC-2** — THE kailOS programs SHALL choose the language from the first set of: the explicit kailOS language setting, `LC_ALL`, `LC_MESSAGES`, `LANG`; French when it starts with `fr`, English otherwise.
- **AC-3** — WHEN a Bash script asks the `kailos` binary for a message with named arguments, THE binary SHALL print the translated text with the arguments in place and no invisible control characters.
- **AC-4** — IF a message is missing in the selected language, THEN THE lookup SHALL return the English text and succeed.
- **AC-5** — IF a message is missing in English, THEN THE lookup SHALL print the message identifier, never an empty string, and exit with a documented non-zero code.
- **AC-6** — IF the English and French files do not define the same identifiers and arguments, THEN `just ci-local` SHALL fail and name them.
- **AC-7** — THE shipped code (Rust under `crates/kailos*`, Bash under `installer/`, `core/`, `modules/`) SHALL name messages by literal identifiers, and IF one is defined in no file, THEN `just ci-local` SHALL fail and name it.
- **AC-8** — WHERE `--json` is given, THE output SHALL be identical under English and French.

## Open questions
| # | Question | Answer |
|---|---|---|
| Q1 | How do Bash scripts read Fluent? | Through a subcommand of the Rust `kailos` binary: one parser, the same fallback rules (AC-3 to AC-5) (2026-12-28, recommended, two agent reviews). |
| Q2 | Where do the files live? | `/usr/share/kailos/locale/<lang>/`, with the XDG data override of C-27 for development, ignored when running as root (2026-12-28, recommended, two agent reviews). |
| Q3 | How does the installer impose the language chosen on its first screen? | Through the explicit kailOS language setting of AC-2, which wins over the locale (2026-12-28, from the agent reviews). |
| Q4 | The live launcher runs before the `kailos` package exists: how is it translated? | Its messages are embedded in the launcher, generated from the same files and checked against them (AC-1) (2026-12-28, from the gate-1 reviews). |

## References
- Decisions: ADR-0035, ADR-0043, ADR-0083.
- Related specs: SPEC-0003 (the `kailos` package), SPEC-0009 (live launcher), SPEC-0010 (installer).
