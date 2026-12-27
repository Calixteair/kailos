---
id: ADR-0052
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0052 — Self-hosted website, documentation and documentation assistant

## Context and problem statement
The project needs a website, documentation and a documentation assistant. The decision states where they run and what stays on GitHub.

## Decision outcome
The website, the documentation and a documentation assistant (RAG) are self-hosted; binaries and the installer stay on GitHub, so an outage of that server blocks no installation.

### Consequences
- Binaries and the installer stay on GitHub.
- An outage of the self-hosted server blocks no installation.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
