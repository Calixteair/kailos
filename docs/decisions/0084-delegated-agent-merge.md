---
id: ADR-0084
status: accepted
date: 2026-12-28
decision-makers: calixteair
specs: []
scoping-migration: false
supersedes: ADR-0055
---

# ADR-0084 — The maintainer may delegate the merge to an agent, under conditions

## Context and problem statement
ADR-0055 said the AI never merges. The maintainer now wants agents to be able to work autonomously on request, which includes merging their own work. Which actions stay reserved, and under what conditions may an agent merge?

## Decision drivers
- Traceability of AI work stays complete.
- Releases and the history of `main` stay under human control.
- Autonomous work must not lower the review bar.

## Considered options
1. Keep "agents never merge".
2. Delegated merge with conditions.

## Decision outcome
Chosen option: **Delegated merge with conditions**, because it keeps the safeguards that matter (traceability, protected `main`, human releases) while letting the maintainer hand over the routine step.

- Commits and PRs written with an AI keep the `Co-Authored-By` trailer and say what was AI-generated and what a human reviewed (restating the trailer part of ADR-0055).
- Agents never push to `main`, never tag and never publish a release.
- The maintainer may delegate the merge and the `spec-approved` label to an agent **in writing**. The agent merges only when:
  - CI is green;
  - two independent, fresh-context agent reviews have been done and their findings are fixed;
  - the PR says that the merge was delegated.
- Without a written delegation, merging stays a maintainer action.

### Consequences
- Good: autonomous work can complete a work item end to end.
- Good: the conditions are checkable from the PR.
- Bad: the human review at merge time is replaced by agent reviews when the maintainer delegates.

### Confirmation
Review of the PR (delegation statement, CI result, review findings); AGENTS.md C-46 and C-49 carry the rule and its amendment row.

## Pros and cons of the options
### Keep "agents never merge"
- Good: simplest, a human sees every merge.
- Bad: blocks autonomous work.

### Delegated merge with conditions
- Good: autonomy with explicit, verifiable gates.
- Bad: relies on the quality of the agent reviews.

## More information
Supersedes ADR-0055. Amendment of 2026-12-28 in `AGENTS.md`.
