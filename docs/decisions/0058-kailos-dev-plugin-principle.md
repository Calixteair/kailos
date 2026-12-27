---
id: ADR-0058
status: accepted
date: 2026-12-17
decision-makers: calixteair
specs: []
scoping-migration: true
supersedes: null
---

# ADR-0058 — kailos-dev plugin: AI orchestrates, the CLI guarantees

## Context and problem statement
AI assistance for kailOS development is packaged as a plugin. The decision states its content and guiding principle, planned for P2.

## Decision outcome
A `kailos-dev` plugin (skills for module, theme, mcp, config, doctor, source and contribute; agents `module-reviewer` and `module-tester`; guard-rail hooks) follows the principle "AI orchestrates, the CLI guarantees", in P2.

### Consequences
- Skills, agents and guard-rail hooks are shipped together in the `kailos-dev` plugin.
- The CLI, not the AI, guarantees the result.

## More information
Migrated from the scoping log (SPEC-0004); decided on 2026-12-17.
