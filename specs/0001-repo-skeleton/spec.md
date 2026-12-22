---
id: SPEC-0001
title: Repository skeleton and minimal CI
status: implemented
tier: T2
author: calixteair
created: 2026-12-17
updated: 2026-12-22
adrs: [ADR-0001, ADR-0002, ADR-0003]
supersedes: null
superseded_by: null
---

# SPEC-0001 — Repository skeleton and minimal CI

## Problem
kailOS has a complete scoping but no code, no build and no CI. Every later lot needs a Cargo workspace, a task runner and checks that run the same way on the developer's machine and on GitHub. The repository becomes public in lot 1: its public architecture must be readable there, and nothing internal may reach its history.

## For whom
- The maintainer and AI agents: one command (`just ci-local`) that tells whether a change is acceptable.
- Contributors, including from forks: the same checks on every pull request, no secret exposed, an architecture they can read.
- SPEC-0002 (method tooling) and SPEC-0003 (packages), which plug into this skeleton.

## Scope
- In: licences, English README, `CHANGELOG.md`, top-level layout, Cargo workspace (edition 2024), `justfile`, pre-commit and pre-push hooks, minimal CI stage 2.
- In: public architecture extracted from the scoping into `docs/architecture/` (English, diagrams included).
- In: checks that the public history holds nothing internal or personal, and that no Markdown link is broken.

## Out of scope
- Method tooling, `docs/process/`, numbered principles of `AGENTS.md`, ADR migration: SPEC-0002.
- Packages and signing: SPEC-0003.
- VM install in `just ci-local` and in CI: lots 2 and 6.
- Creating the private scoping repository, making the repository public: maintainer actions.

## Acceptance criteria
- **AC-1** — THE repository SHALL contain `LICENSE-MIT`, `LICENSE-APACHE`, `README.md`, `CHANGELOG.md` and the directories `core/`, `modules/`, `installer/`, `crates/`, `specs/`, `docs/`.
- **AC-2** — THE `README.md` SHALL contain the sections `What it is`, `Status`, `Install`, `Contributing` and `License`, in this order.
- **AC-3** — WHEN `cargo clippy --workspace --all-targets -- -D warnings` runs on a clean checkout, THE workspace (edition 2024) SHALL build with no warning.
- **AC-4** — WHEN `just ci-local` runs, THE task runner SHALL run format check, clippy, Rust tests, shellcheck, bats, cargo-deny, the secret scan and the link check, and SHALL exit non-zero if any of them fails.
- **AC-5** — IF a staged change fails format, clippy or shellcheck, THEN THE pre-commit hook (`.githooks/pre-commit`, enabled by `just hooks`) SHALL block the commit and name the failing check.
- **AC-6** — WHEN a pull request is opened, including from a fork, THE stage 2 workflow SHALL run the checks of AC-4 without access to any repository secret.
- **AC-7** — THE directory `docs/architecture/` SHALL hold the public architecture overview in English, and every Mermaid block in it SHALL parse.
- **AC-8** — IF the secret scan finds a secret anywhere in the repository history, THEN THE stage 2 workflow SHALL fail and name the commit and file.
- **AC-9** — IF an outgoing commit contains an entry of the forbidden-strings list (`$XDG_CONFIG_HOME/kailos-dev/forbidden-strings`, kept outside the repository), THEN THE pre-push hook (`.githooks/pre-push`) SHALL block the push and name the commit and file.
- **AC-10** — IF a relative link in a tracked Markdown file points to a missing path, THEN THE link check SHALL fail and name the file and line.

## Open questions
| # | Question | Answer |
|---|---|---|
| Q1 | The first draft (20 criteria) broke the one-page / ~10-files rule. Split? | Yes, into three specs: SPEC-0001 skeleton + CI, SPEC-0002 method tooling, SPEC-0003 packages (2026-12-17). |
| Q2 | Internal scoping notes were in the first local commit. Rewrite history or start fresh? | History rewritten on 2026-12-17 before any push: the internal notes were removed from the first commit and are excluded locally. AC-8 to AC-10 keep it that way. |
| Q3 | Git hooks (AC-5, AC-9): `pre-commit` framework (Python, dev only) or plain git hooks installed by `just hooks`? | Plain Bash hooks in `.githooks/`, enabled by `just hooks` (`core.hooksPath`); no Python, no third-party binary; CI catches contributors who skip them (2026-12-18). |

## References
- Scoping notes (private): lot 1 of phase P1, CI stages 1 and 2, technical defaults.
- Related specs: SPEC-0002, SPEC-0003.
