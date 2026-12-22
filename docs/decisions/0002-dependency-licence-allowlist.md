---
id: ADR-0002
status: accepted
date: 2026-12-21
decision-makers: calixteair
specs: [SPEC-0001]
scoping-migration: false
supersedes: null
---

# ADR-0002 — Dependency licence allowlist

## Context and problem statement
kailOS is licensed MIT OR Apache-2.0 and every dependency must pass `cargo-deny`. Which dependency licences are accepted without discussion?

## Decision drivers
- Keep kailOS distributable under MIT OR Apache-2.0.
- Avoid case-by-case debates for common permissive licences.
- Refuse strong copyleft (GPL, AGPL, LGPL) in shipped binaries.

## Considered options
1. Permissive licences only
2. Permissive licences plus MPL-2.0
3. Any OSI licence, reviewed per dependency

## Decision outcome
Chosen option: **permissive licences plus MPL-2.0**: MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unicode-3.0, MPL-2.0. Everything else is refused; an exception needs its own ADR. MPL-2.0 is accepted because its copyleft is limited to the modified files and several well-maintained crates use it.

### Consequences
- Good: `cargo deny check` enforces the rule on every pull request.
- Bad: a useful crate under another licence needs an ADR before it is added.

### Confirmation
`deny.toml` `[licenses]` section; `just deny` in `just ci-local` and CI.

## Pros and cons of the options
### Permissive only
- Good: simplest.
- Bad: refuses common, harmless MPL-2.0 crates.

### Permissive plus MPL-2.0
- Good: covers almost the whole useful ecosystem, file-level copyleft only.
- Bad: modified MPL files must stay MPL; noted in reviews.

### Any OSI licence
- Good: maximum choice.
- Bad: lets copyleft slip into shipped binaries; every addition becomes a debate.

## More information
Plan: `specs/0001-repo-skeleton/plan.md` (choice Q-B). Related: `AGENTS.md` §3.
