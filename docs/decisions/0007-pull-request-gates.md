---
id: ADR-0007
status: accepted
date: 2026-12-22
decision-makers: calixteair
specs: [SPEC-0002]
scoping-migration: false
supersedes: null
---

# ADR-0007 — Pull request gates in a read-only workflow, maintainers in a file

## Context and problem statement
CI must refuse a pull request whose spec was not approved by a maintainer, or that changes behaviour without its spec. This needs the labels and who set them, and must react when a label changes. Where does this run, and who counts as a maintainer?

## Decision drivers
- Pull requests from forks get a read-only token and no secret.
- A label change must not rebuild and retest everything.
- A pull request must not be able to approve itself.

## Considered options
1. Separate workflow with read-only scopes, maintainers listed in `.github/MAINTAINERS`
2. Gates inside the `ci` workflow
3. Repository permissions read from the GitHub API

## Decision outcome
Chosen option: **a separate workflow, `pr-gates.yml`**, with `contents`, `pull-requests` and `issues` in read. It runs on pushes, edits and label changes. A maintainer is a handle listed in `.github/MAINTAINERS`, read from the base revision, so a pull request cannot add its own author.

### Consequences
- Good: setting the label starts a short job and turns the gate green.
- Bad: a pull request can still edit the workflow or the tool itself; the maintainer's review and merge (gate 3) remain the last barrier.

### Confirmation
`tests/ci/workflows.bats` refuses any write scope; `tests/method/pr-gates.bats` checks the triggers and the command; integration tests of `kailos-spec` cover labels set by someone else.

## Pros and cons of the options
### Separate workflow and maintainers file
- Good: fast, simple, reviewed like code.
- Bad: one file to keep up to date.

### Inside `ci`
- Good: one workflow.
- Bad: every label change reruns all checks, with more scopes for all of them.

### Permissions from the API
- Good: no file to maintain.
- Bad: needs wider scopes and changes with repository settings, outside review.

## More information
Plan: `specs/0002-method-tooling/plan.md` (choice Q-B).
