---
id: ADR-0068
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0068 — Coding-agent sandbox with four profiles

## Context and problem statement
Coding agents (Claude Code, OpenCode) need a sandbox. This decision defines four profiles and the tools that enforce them, and excludes kailOS's own AI features.

## Decision outcome
The sandbox for coding agents (Claude Code, OpenCode), not for kailOS's own AI features, has four profiles (Cautious, Balanced as default, Autonomous, Free), adjustable per project and line by line, using bubblewrap and Landlock, with stronger safety nets as more is delegated.

### Consequences
- Users pick Cautious, Balanced (default), Autonomous or Free, adjustable per project and line by line.
- bubblewrap and Landlock enforce the sandbox, with stronger safety nets as more is delegated.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
