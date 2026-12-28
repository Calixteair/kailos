---
spec: SPEC-0002
status: approved     # draft | approved (gate 2, maintainer only)
updated: 2026-12-22
---

# Plan — SPEC-0002

## Design

### `kailos-spec`: one dev binary, offline
`crates/kailos-spec/` is a binary crate of the workspace, `publish = false`, never packaged (SPEC-0003 packages only `kailos`). It reads the repository and git, never the network:

| Command | Does | Criteria |
|---|---|---|
| `kailos-spec check [--base <rev>] [--pr <event.json>] [--strict]` | every repository rule below; with `--base`, also the diff rules; with `--pr`, also the pull request rules | AC-1…AC-10, AC-15, AC-16 |
| `kailos-spec matrix [--check]` | regenerates `docs/traceability.md`; `--check` fails if the committed file differs | AC-4, AC-11, AC-12 |
| `kailos-spec metrics --data <dir>` | writes `docs/process/metrics.md` from pull request data fetched beforehand | AC-13 |
| `kailos-spec new <slug>` | copies `specs/_template/` to the next free `specs/NNNN-<slug>/`, fills `id`, dates, `status: draft`, and `author` from `git config kailos.handle` when set (amended 2026-12-28: never from `user.name`) | AC-10 |

Output: one line per finding, `path:line: <rule>: message`, then a summary. Exit codes: 0 clean, 1 findings, 2 usage or I/O error. Messages are English only: a dev tool that is never shipped is not user-facing (see Q-E).

GitHub data never enters the Rust code through the network: the workflow and `tools/fetch-pr-data.sh` call `gh api` and write JSON files that `kailos-spec` reads. Git is called as a subprocess (`git diff --name-only`, `git show <rev>:<path>`), no git library.

### Repository rules (`check`)
- **Specs** (AC-5, AC-10): every `specs/NNNN-*/spec.md` (the `_template/` folder is skipped) has a header with the template's keys; `id` matches the folder number; `status` is one of `draft clarified approved planned implemented superseded`; dates are `YYYY-MM-DD`; `adrs` name existing ADR files; `supersedes` / `superseded_by` are `null` or an existing spec. Findings carry the header line.
- **EARS** (AC-6): each `- **AC-n** — text` must read `[WHERE x,] [WHILE x,] [WHEN x, | IF x, THEN] [THE] <component> SHALL <response>`; a ubiquitous criterion (no prefix) must start with `THE`. Placeholders `…` count as text, so a fresh template passes (AC-10).
- **Verification rows** (AC-1): when `plan.md` exists, and always for status `planned` or `implemented`, every `AC-n` of the spec has a row `| AC-n |` in the plan's Verification table.
- **Test citations** (AC-2, AC-3): every tracked `*.rs` function marked `#[test]` or `#[tokio::test]` and every bats `@test` must have, in the comment block right above it, `verifies: SPEC-NNNN/AC-n` (one or more, comma separated) or `verifies: internal — <reason>` (non-empty reason). Each cited criterion must exist. Paths under a `fixtures/` directory are skipped (the tool's own test fixtures).
- **ADRs** (AC-7): an ADR is orphaned when no spec lists it in `adrs`, no other ADR names it (`supersedes` or `ADR-NNNN` in its text), and it lacks `scoping-migration: true`.

### Diff rules (`check --base <rev>`)
- **Behaviour drift** (AC-8): for each file changed since `<rev>`, find the `implemented` specs whose `plan.md` Files touched table lists it (exact path or glob such as `tests/**`). If none of those specs, and no other spec listing the file, changed in the same diff, the finding names the spec. With `--pr`, the `no-behaviour-change` label set by a maintainer clears it. Without `--strict` (local runs, labels unknown) drift findings are warnings; CI runs `--strict`.
- **Principles** (AC-9): `AGENTS.md` principles carry stable IDs (`**C-n**`, Q-C). If the text of a `C-n` bullet differs from `<rev>` and the amendment log gained no row, the check fails and names the principle.

### Pull request rules (`check --pr <event.json>`)
`event.json` holds the pull request body, labels and the label events (who added which label), written by the workflow with `gh api`. Maintainers are listed in `.github/MAINTAINERS` (Q-B).
- **Spec field** (AC-15): if the diff touches `core/`, `modules/`, `installer/` or `crates/`, the body's `Spec:` line must name an existing spec, `T0` or `T1`.
- **Approval** (AC-16): if `Spec:` names a T2 spec, the `spec-approved` label must be present and its latest `labeled` event must come from a maintainer.

### Traceability matrix (AC-4, AC-11, AC-12)
`docs/traceability.md` is generated, never edited: per spec, one row per criterion with its verification (from `plan.md`) and the tests citing it (path and test name); then an **Internal tests** section with the count per crate (Rust) or per `tests/<dir>` (bats) and each reason. `just spec-check` runs `matrix --check`.

### Metrics (AC-13)
`just metrics` runs `tools/fetch-pr-data.sh` (merged PRs, their commits, reviews, check runs, through `gh api`) into a temporary directory, then `kailos-spec metrics --data <dir>`. Per spec named in `Spec:` fields: duration from the first commit of its first PR to the merge of its last PR; correction loops = reviews with `CHANGES_REQUESTED` plus failed check runs on its PRs. Run by the maintainer, the result committed like any doc; no scheduled workflow (it would need write access).

### Task runner and CI (AC-12, AC-14, AC-15, AC-16)
- `just spec-check` = `kailos-spec check` (+ `--base origin/main` when that ref exists) then `kailos-spec matrix --check`, inside `kailos-dev`. Added to `_ci-local`, so `just ci-local` and the `ci` workflow run it (AC-14).
- New workflow `.github/workflows/pr-gates.yml`: `pull_request` with types `opened synchronize reopened edited labeled unlabeled`; permissions `contents: read`, `pull-requests: read`, `issues: read` (read only, no secret); writes `event.json` with `gh api` (`GH_TOKEN: ${{ github.token }}`, PR data only through files and environment variables, never interpolated into `run:`), then runs `kailos-spec check --base <base sha> --pr event.json --strict`. Fork PRs get the same read-only token.
- `tests/ci/workflows.bats` (SPEC-0001 AC-6) currently requires `permissions` to be exactly `contents: read`; it is relaxed to "read-only scopes only, never `write`", AC-6 itself is unchanged.

### Agent hook (AC-17, AC-18)
`.claude/hooks/spec-gate.sh`, registered in `.claude/settings.json` as a `PreToolUse` hook on `Edit|Write|NotebookEdit`. It reads the tool input with `jq` (documented prerequisite; without `jq` it warns and allows, CI stays the gate), takes the branch name, and:
- no `<type>/NNNN-<slug>` pattern → allow (AC-18);
- target path under `specs/` or `docs/` → allow;
- otherwise read `status` of `specs/NNNN-*/spec.md`: `approved`, `planned`, `implemented` allow; `draft`, `clarified`, `superseded` or no spec deny, with the reason and the spec path on stderr (exit 2, AC-17).

### Skills, templates, process guide (AC-19, AC-20)
- `.claude/skills/{spec,clarify,plan,tasks,implement,verify,review}/SKILL.md`: short instructions that follow `docs/process/`, call `kailos-spec new`, `just spec-check`, and the harness agents; `AGENTS.md` gains a section describing each step for other tools.
- `docs/process/README.md`: tiers T0/T1/T2, the circuit (Mermaid), the three gates, the spec lifecycle, labels, how tests cite criteria; `docs/process/metrics.md` generated.
- `.github/pull_request_template.md`: `Spec:` line, tier, verification table, AI disclosure.
- `AGENTS.md`: principles numbered `C-1…` (amendment), link to `docs/process/`, skills section, fix of the spec path (`specs/NNNN-slug/`, not `specs/SPEC-NNNN-*/`), dev-tool exemption in §8 (amendment, Q-E).
- Labels `no-behaviour-change` and `spec-approved` (already created) described in `docs/process/README.md`; creating the label is part of the implementation.

## Files touched
| Path | Change | Notes |
|---|---|---|
| `crates/kailos-spec/{Cargo.toml,src/*.rs}` | new | `main`, `header`, `spec`, `ears`, `citations`, `adr`, `diff`, `pr`, `matrix`, `metrics`, `report` |
| `crates/kailos-spec/tests/**` | new | integration tests on fixture repositories (`tests/fixtures/`) |
| `Cargo.lock` | edit | `serde`, `serde_json` (Q-A) |
| `justfile` | edit | `spec-check`, `spec-matrix`, `spec-new`, `metrics`; `spec-check` added to `_ci-local` |
| `tools/fetch-pr-data.sh` | new | `gh api` → JSON files |
| `tools/dev/Containerfile`, `.gitignore` | edit | `jq`, for the hook tests; temporary metrics directory |
| `.github/workflows/pr-gates.yml` | new | |
| `.github/workflows/mermaid.yml` | edit | comment: `docs/process/` diagrams are checked too |
| `.github/pull_request_template.md`, `.github/MAINTAINERS` | new | |
| `.claude/settings.json`, `.claude/hooks/spec-gate.sh` | new | |
| `.claude/skills/*/SKILL.md` | new | seven skills |
| `docs/process/README.md`, `docs/process/metrics.md` | new | `metrics.md` generated |
| `docs/traceability.md` | new | generated |
| `AGENTS.md` | edit | amendment: `C-n` IDs, skills, links, §8 dev tools |
| `README.md`, `CHANGELOG.md` | edit | contributing steps, changelog entry |
| `tests/ci/workflows.bats`, `tests/ci/ci-local.bats`, `tests/ci/deny.bats`, `tests/fixtures/stub-tool` | edit | read-only scopes instead of exactly `contents: read`; `spec-check` in the expected order |
| `tests/method/*.bats` | new | hook, skills, process guide, workflow |

More than ten files, but one subject; the spec was approved with this size (its Q8 already moved the ADR migration out).

## Decisions to record
- ADR: `kailos-spec` stays offline; GitHub data is fetched by `gh` into files (Q-A, Q-G).
- ADR: principles numbered per bullet, `C-n`, never renumbered (Q-C).
- ADR: pull request gates in a separate read-only workflow, maintainers listed in `.github/MAINTAINERS` (Q-B).
- `AGENTS.md` amendment: §8 exempts never-shipped dev tools from Fluent (Q-E).

## Risks
| Risk | Mitigation |
|---|---|
| Project skills `/plan` or `/review` collide with built-in Claude Code commands | check at implementation; on collision, rename with a `kailos-` prefix through a spec amendment (AC-19 wording) |
| EARS parser too strict or too lax for existing specs | the four existing specs are a fixture: `just spec-check` must pass on them before merge |
| Drift rule noisy on refactors | `no-behaviour-change` label; warnings only locally |
| Label event API needs scopes a fork token lacks | `issues: read` and `pull-requests: read` are granted to fork PR tokens on public repositories; verified on the first run while the repo is private (at the time, 2026-12) |
| `jq` missing on a contributor machine | hook warns and allows; CI gates (AC-15, AC-16) still apply |
| Generated files conflict between parallel PRs | regenerate with `just spec-matrix` after rebase; CI says so |

## Verification
| Criterion | Kind | Verification |
|---|---|---|
| AC-1 | integration test | `crates/kailos-spec/tests/check.rs::missing_verification_row` |
| AC-2 | integration test | `crates/kailos-spec/tests/check.rs::citation_of_unknown_criterion` |
| AC-3 | integration test | `crates/kailos-spec/tests/check.rs::test_without_citation` (Rust and bats cases) |
| AC-4 | integration test | `crates/kailos-spec/tests/matrix.rs::internal_tests_counted_per_crate` |
| AC-5 | integration test | `crates/kailos-spec/tests/check.rs::invalid_header_reports_line` |
| AC-6 | unit + integration | `crates/kailos-spec/src/ears.rs::tests`, `tests/check.rs::non_ears_criterion` |
| AC-7 | integration test | `crates/kailos-spec/tests/check.rs::orphan_adr` |
| AC-8 | integration test | `crates/kailos-spec/tests/diff.rs::drift_without_spec_change` (+ label and newer-spec cases) |
| AC-9 | integration test | `crates/kailos-spec/tests/diff.rs::principle_changed_without_amendment` |
| AC-10 | integration test | `crates/kailos-spec/tests/new.rs::new_spec_passes_check` |
| AC-11 | integration test | `crates/kailos-spec/tests/matrix.rs::matrix_regenerated` |
| AC-12 | integration test + command | `tests/matrix.rs::matrix_check_detects_drift`; `just spec-check` in CI |
| AC-13 | integration test | `crates/kailos-spec/tests/metrics.rs::duration_and_loops_from_fixture` |
| AC-14 | bats | `tests/ci/ci-local.bats` gains `spec-check` in the expected order |
| AC-15 | integration test | `crates/kailos-spec/tests/pr.rs::code_change_without_spec_field` |
| AC-16 | integration test | `crates/kailos-spec/tests/pr.rs::label_missing_or_set_by_non_maintainer` |
| AC-17 | bats | `tests/method/spec-gate.bats` — branch `feat/0099-x`, draft spec, edit under `crates/` denied with reason |
| AC-18 | bats | `tests/method/spec-gate.bats` — branch without number, edit allowed |
| AC-19 | bats | `tests/method/skills.bats` — seven `SKILL.md` with matching `name`, each named in `AGENTS.md` |
| AC-20 | bats | `tests/method/process.bats` — `docs/process/README.md` has the tiers, circuit, gates and lifecycle sections; `AGENTS.md` links it |

## Choices to confirm at gate 2
Recommended options are written into the design above; merging this plan confirms them.

| # | Choice | Recommended | Alternative |
|---|---|---|---|
| Q-A | `kailos-spec` dependencies | `serde` + `serde_json` only (PR JSON); hand-parsed spec header and CLI | `clap` + a YAML crate (more code pulled in, `serde_yaml` is unmaintained) |
| Q-B | Who counts as maintainer for labels | `.github/MAINTAINERS` (GitHub handles, reviewed like code) | ask the API for admin permission (needs broader token scopes) |
| Q-C | Principle numbering | one stable ID per bullet (`C-1`…`C-n`), new bullets take the next number | one ID per section (`C-1` = §1): coarser, any wording fix needs an amendment |
| Q-D | Agent hook language | Bash + `jq` (prerequisite), warn and allow without `jq` | a `kailos-spec hook` subcommand (needs the tool built on the host) |
| Q-E | Fluent for dev tools | amend §8: never-shipped dev tools (`kailos-spec`, `tools/`) are English only | translate `kailos-spec` messages |
| Q-F | Drift rule locally | warning without `--strict`, blocking in CI | always blocking (refactors need the label before the first local run) |
| Q-G | Metrics refresh | `just metrics` by the maintainer, file committed | scheduled workflow (needs write permission) |
