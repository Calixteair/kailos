---
spec: SPEC-0002
updated: 2026-12-22
---

# Tasks — SPEC-0002

<!-- Batches with disjoint files: one agent per batch, batches of a wave run
in parallel. Every batch names the command that proves it is done. -->

| Batch | Wave | Files owned | Criteria | Verification | Status |
|---|---|---|---|---|---|
| B1 | 1 | `crates/kailos-spec/**` (core: header, spec, ears, citations, adr, report, matrix, new), `Cargo.lock` | AC-1 to AC-7, AC-10, AC-11 | `cargo test -p kailos-spec`; `kailos-spec check` clean on this repository | done |
| B2 | 1 | `AGENTS.md`, `README.md`, `docs/process/README.md`, `.claude/skills/**`, `.github/pull_request_template.md`, `.github/MAINTAINERS`, `tests/method/skills.bats`, `tests/method/process.bats` | AC-19, AC-20 | `bats tests/method/` | done |
| B3 | 1 | `.claude/settings.json`, `.claude/hooks/spec-gate.sh`, `tests/method/spec-gate.bats` | AC-17, AC-18 | `bats tests/method/spec-gate.bats` | done |
| B4 | 2 | `crates/kailos-spec/**` (diff, pr, metrics, CLI options) | AC-8, AC-9, AC-13, AC-15, AC-16 | `cargo test -p kailos-spec` | done |
| B5 | 2 | `justfile`, `tools/dev/Containerfile`, `tools/fetch-pr-data.sh`, `.github/workflows/pr-gates.yml`, `tests/ci/ci-local.bats`, `tests/ci/workflows.bats`, `tests/method/pr-gates.bats` | AC-12, AC-14, AC-15, AC-16 | `just ci-local` | done |
| B6 | 3 | `docs/traceability.md`, `docs/process/metrics.md` (generated), `CHANGELOG.md`, `docs/decisions/0005-*` to `0007-*`, `specs/0002-method-tooling/*` | AC-11, AC-12, AC-13 | `just spec-check` | done |

Status: `todo` → `doing` → `done` (verified) or `blocked` (say why below).

Shared contract (all batches):
- CLI: `kailos-spec check [--base <rev>] [--pr <event.json>] [--strict]`, `matrix [--check]`, `metrics --data <dir>`, `new <slug>`; exit 0 clean, 1 findings, 2 usage or I/O error; findings as `path:line: <rule>: message`.
- Principle IDs in `AGENTS.md`: a principle bullet starts with `- **C-n** ` (sequential, never renumbered); the amendment log is the table under `## Amendment log`.
- Citation syntax: `verifies: SPEC-NNNN/AC-n[, SPEC-NNNN/AC-n…]` or `verifies: internal — <reason>` (`-` accepted for `—`), in the comment block right above the test. Paths containing a `fixtures/` directory are skipped.
- `.github/MAINTAINERS`: one GitHub handle per line, `#` comments.
- `event.json` (written by `pr-gates.yml`, read by `check --pr`): `{"number": 5, "body": "…", "labels": ["spec-approved"], "label_events": [{"event": "labeled", "label": "spec-approved", "actor": "handle", "created_at": "2026-12-22T09:33:45Z"}]}`; `event` is `labeled` or `unlabeled`; `body` may be null.
- Metrics data (written by `tools/fetch-pr-data.sh`, read by `metrics --data <dir>`): `<dir>/pulls.json`, an array of merged pull requests `{"number": 3, "body": "…", "merged_at": "…Z", "commits": [{"sha": "…", "date": "…Z"}], "reviews": [{"state": "CHANGES_REQUESTED"}], "failed_runs": 0}`.
- Maintainers and labels are judged with `.github/MAINTAINERS` of the **base** revision, so a pull request cannot add its own author; the head version is used only when the base has none.
- Core first (the method tooling must not delay the first code): `check` and `matrix` are done before the diff rules, PR rules and metrics.

## Final checklist
- [x] Every criterion verified by its command (`/verify`); AC-15 and AC-16 also on this pull request in GitHub Actions
- [x] `just ci-local` passes
- [x] `just spec-check` passes, traceability matrix regenerated
- [x] Fresh-context review done (`/review`): no blocker, six should-fix and most nits fixed
- [x] Docs, changelog and affected `docs/architecture/` diagrams updated
- [x] Spec status set to `implemented` after merge
