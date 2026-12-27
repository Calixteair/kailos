---
id: ADR-0071
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0071 — Secrets through `kailos secret` and interchangeable providers

## Context and problem statement
kailOS needs a way to handle secrets. The decision defines a single intermediary and interchangeable providers.

## Decision outcome
Secrets go through a single public intermediary, `kailos secret` (rights checked per profile and project, journal, stores nothing); providers are interchangeable modules (KeePassXC by default, Bitwarden, pass, OpenBao, gnome-keyring). Two KeePassXC vaults: a personal vault never exposed to agents, from which one shared group is synchronised one-way through KeeShare into an agents vault, the only one exposed. The sandbox blocks direct keyring access; extras (sync, server) are modules.

### Consequences
- `kailos secret` stores nothing and checks rights per profile and project, with a journal.
- Only the agents vault is exposed to agents; the sandbox blocks direct keyring access.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
