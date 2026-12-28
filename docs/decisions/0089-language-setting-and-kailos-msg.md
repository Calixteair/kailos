---
id: ADR-0089
status: accepted
date: 2026-12-28
decision-makers: calixteair
specs: [SPEC-0007]
scoping-migration: false
supersedes: null
---

# ADR-0089 — Language setting and `kailos msg`

## Context and problem statement
Every user-facing string goes through Fluent (C-41), in Rust and in the Bash installer. Which setting picks the language, where is it stored, and how does Bash read Fluent messages without a second parser?

## Decision drivers
- One source of translations for Rust and Bash.
- The user's `~/.config/kailos/user/` and `kailos.toml` are never written by kailOS (C-13).
- Works offline, no polling, no new dependency for Bash.

## Considered options
1. Persistent setting: `/etc/kailos/lang` (system, written by the installer as root) plus the `KAILOS_LANG` variable. Bash access: one process per message through `kailos msg`.
2. Persistent setting: a `language` key in the user's `kailos.toml` (needs its schema, user-owned). Bash access: a generated Bash associative array per screen.

## Decision outcome
Chosen option: **1** (plan questions Q-A and Q-B).

- Language order, first non-empty value wins: `KAILOS_LANG`, first line of `/etc/kailos/lang`, `LC_ALL`, `LC_MESSAGES`, `LANG`. A value starting with `fr` (case-insensitive) selects French, anything else English.
- Bash reads Fluent only through the `kailos msg <id> [-a name=value]... [--lang xx]` binary; it never parses `.ftl` itself.
- `kailos i18n`, named in the architecture notes, is renamed `kailos msg`.
- Fluent files are installed to `/usr/share/kailos/locale/<lang>/`; the XDG override `~/.local/share/kailos/locale` is ignored when the effective uid is 0 (C-27).
- One exit-code table for every `kailos` subcommand:

| Code | Meaning |
|---|---|
| 0 | success (skips and fallbacks included) |
| 1 | runtime error (I/O, invalid declaration; the file is named) |
| 2 | usage error |
| 3 | refused: running as root where forbidden |
| 4 | not found: `msg` id defined in no language |
| 5 | locale directory or `.ftl` unreadable or invalid |
| 6 | operation refused by a safety rule (`link --adopt`) |

### Consequences
- Good: one parser and one fallback rule; the language is a system setting that never touches user files.
- Bad: one process per message in Bash (about 1 ms; a batch mode can come later if a measurement justifies it, C-39); no per-user language setting until a `kailos.toml` schema exists.

### Confirmation
`crates/kailos/tests/msg.rs` and `i18n_catalog.rs` (SPEC-0007 AC-2 to AC-6); `packaging/tests/kailos-msg.bats` (AC-1 and the root case of AC-2).
