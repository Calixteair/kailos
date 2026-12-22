---
id: ADR-0005
status: accepted
date: 2026-12-22
decision-makers: calixteair
specs: [SPEC-0002]
scoping-migration: false
supersedes: null
---

# ADR-0005 — The method tool stays offline, GitHub data comes as files

## Context and problem statement
`kailos-spec` checks specs, tests and pull requests, and computes metrics. Some rules need GitHub data: pull request body, labels, who set them, reviews, failed runs. Should the tool talk to GitHub itself?

## Decision drivers
- Few, well-maintained dependencies.
- The access token must stay away from code built from a pull request.
- Rules testable without a network.

## Considered options
1. `gh api` writes JSON files, `kailos-spec` only reads files and git
2. An HTTP client and a GitHub library inside `kailos-spec`

## Decision outcome
Chosen option: **JSON files written by `gh api`**. The workflow step that holds the token only fetches data; the step that runs code from the pull request has no token. `kailos-spec` depends on `serde` and `serde_json` only; the spec header and the command line are parsed by hand.

### Consequences
- Good: every rule is tested on fixtures; no network code to maintain.
- Bad: the JSON format is a contract between shell scripts and Rust, kept in `specs/0002-method-tooling/tasks.md` and in the tests.

### Confirmation
`tests/method/pr-gates.bats` checks that only the fetching step receives the token; `Cargo.lock` and `just deny` show the dependencies.

## Pros and cons of the options
### JSON files
- Good: small, testable, token isolated.
- Bad: one more file format.

### HTTP client in the tool
- Good: a single command does everything.
- Bad: dozens of dependencies, and the token given to code under review.

## More information
Plan: `specs/0002-method-tooling/plan.md` (choices Q-A, Q-G).
