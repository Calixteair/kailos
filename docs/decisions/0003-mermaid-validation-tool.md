---
id: ADR-0003
status: accepted
date: 2026-12-21
decision-makers: calixteair
specs: [SPEC-0001]
scoping-migration: false
supersedes: null
---

# ADR-0003 — Validate Mermaid diagrams with the official mermaid-cli image

## Context and problem statement
`docs/architecture/` relies on Mermaid diagrams rendered by GitHub. A diagram that does not parse shows as an error to readers. How do we check that every diagram parses?

## Decision drivers
- Same grammar as GitHub's renderer.
- No browser installed on the host; runs headless.
- Large tool: should not slow every check.

## Considered options
1. Official `mermaid-cli` container image, CI job on `docs/**` changes, local `just mermaid` on demand
2. A third-party Mermaid linter
3. No automatic check, review only

## Decision outcome
Chosen option: **official `mermaid-cli` image**, because it uses the upstream Mermaid parser and runs headless in a container. No official validator works without a browser engine, and the image bundles one.

### Consequences
- Good: a diagram that fails to render fails the `mermaid` workflow.
- Bad: the image is large, so `just mermaid` is not part of `just ci-local` and the CI job only runs when `docs/**` changes.

### Confirmation
`tools/check-mermaid.sh`, `just mermaid`, `.github/workflows/mermaid.yml`.

## Pros and cons of the options
### Official mermaid-cli image
- Good: upstream parser, headless, pinned version.
- Bad: large download.

### Third-party linter
- Good: small and fast.
- Bad: its grammar can lag behind GitHub's renderer.

### Review only
- Good: no tooling.
- Bad: broken diagrams reach readers.

## More information
Plan: `specs/0001-repo-skeleton/plan.md` (choice Q-D).
