---
id: ADR-0072
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0072 — Default secret rules

## Context and problem statement
Secrets need safe defaults. This decision lists the default rules and who checks them.

## Decision outcome
Default secret rules: agents get dedicated, limited tokens (never the main password or sudo), the key file is never synchronised, and vaults lock automatically. The installer and `kailos doctor` check these rules. They limit the damage if an agent is tricked or a server is compromised.

### Consequences
- The installer and `kailos doctor` check these rules.
- The damage is limited if an agent is tricked or a server is compromised.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
