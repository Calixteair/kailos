---
id: ADR-0044
status: superseded by ADR-0062
date: 2026-12-17
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0044 — Binaries published on GitHub Releases, signed with minisign

## Context and problem statement
Binaries need a distribution channel and an integrity check. The decision names GitHub Releases with signatures and checksums.

## Decision outcome
Binaries are published on GitHub Releases, signed with minisign and checked with sha256.

### Consequences
- Binaries are downloaded from GitHub Releases.
- They are verified with a minisign signature and a sha256 checksum.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
