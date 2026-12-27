---
id: ADR-0045
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0045 — Four-stage CI/CD with a self-hosted server

## Context and problem statement
Checks must run at several levels while keeping untrusted code away from the self-hosted server. The decision defines four stages and where pull request code may run.

## Decision outcome
CI/CD has four stages: local checks, GitHub Actions on disposable runners (including KVM virtual machines), a self-hosted CI server (security scan and an AI review on a size-limited diff, only once stage 2 is green), then the signed release. Pull request code runs only on the disposable runners, never on the self-hosted server.

### Consequences
- The self-hosted server runs only after stage 2 is green.
- Pull request code runs only on the disposable runners.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
