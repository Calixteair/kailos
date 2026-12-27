---
spec: SPEC-0004
updated: 2026-12-28
---

# Tasks — SPEC-0004

<!-- Batches with disjoint files: one agent per batch, batches of a wave run
in parallel. Every batch names the command that proves it is done. -->

The triage list is private (maintainer machine only): approved row by row on 2026-12-28 (block approval after two independent agent reviews), 75 new ADRs to write. Its `ADR` column already holds the number of every ADR to write: **ADR-0009 to ADR-0083** (chronological order of the original decisions); five rows point to ADRs already published (ADR-0001 to ADR-0004, ADR-0008). Agents that write ADRs read their rows from the private list on this machine and never copy private columns (French text, remarks) into the repository.

| Batch | Wave | Files owned | Criteria | Verification | Status |
|---|---|---|---|---|---|
| B1 | 1 | `tools/triage-check.sh`, `tests/decisions/**`, `justfile` | AC-1, AC-2, AC-4, AC-5, AC-6, AC-7 | `tools/dev/run.sh bats tests/decisions/` and `shellcheck` | done |
| B2 | 1 | `crates/kailos-spec/src/adr.rs` (and its tests), `docs/decisions/_template.md` | AC-5 (a decision replacing two) | `tools/dev/run.sh cargo test -p kailos-spec && tools/dev/run.sh cargo clippy -p kailos-spec --all-targets -- -D warnings` | done |
| B3 | 1 | `docs/decisions/0009-*.md` … `0033-*.md` | AC-2, AC-3, AC-4, AC-5, AC-6 | B6 runs `triage-check.sh --adrs` and `just spec-check` | done |
| B4 | 1 | `docs/decisions/0034-*.md` … `0058-*.md` | AC-2, AC-3, AC-4, AC-5, AC-6 | idem | done |
| B5 | 1 | `docs/decisions/0059-*.md` … `0083-*.md` | AC-2, AC-3, AC-4, AC-5, AC-6 | idem | done |
| B6 | 2 | `docs/architecture/ci.md`, `docs/architecture/README.md`, `CHANGELOG.md`, `docs/traceability.md`, `specs/0004-scoping-adrs/*` | all (verification run) | `tools/triage-check.sh <list> --adrs docs/decisions && just forbidden-scan && just ci-local` | done |

Status: `todo` → `doing` → `done` (verified) or `blocked` (say why below).

- B3 to B5 write ADRs only; B6 fixes cross-batch issues found by `triage-check.sh` and `just spec-check`.
- Superseded chains crossing batches: ADR-0023 is superseded by ADR-0013 (same batch B3); ADR-0033 by ADR-0025 (B3); ADR-0032 (B3) and ADR-0044 (B4) by ADR-0062 (B5), whose header uses the list form `supersedes: [ADR-0032, ADR-0044]` added by B2.
- After the merge (AC-7): the private decision log gets its frozen header and `triage-check.sh --frozen` is run on the maintainer machine.

## Shared contract

**ADR file** `docs/decisions/NNNN-<slug>.md`, slug in English from the approved wording (lowercase, hyphens, at most six words):

```markdown
---
id: ADR-NNNN
status: accepted                 # or: superseded by ADR-NNNN
date: YYYY-MM-DD                 # the original decision date (list column 2)
decision-makers: calixteair
specs: []                        # specs that later relied on it, when obvious (SPEC-0001…0006)
scoping-migration: true
supersedes: null                 # ADR-NNNN, or [ADR-NNNN, ADR-NNNN] for a decision replacing two
---

# ADR-NNNN — <English title derived from the approved wording>

## Context and problem statement
Two or three neutral sentences derived from the approved wording only.

## Decision outcome
<the approved English wording, verbatim>

### Consequences
- One to three neutral bullets that follow from the wording itself.

## More information
Migrated from the scoping log (SPEC-0004); decided on YYYY-MM-DD.
```

- Short form (plan Q-A): no "Considered options" or "Pros and cons" unless the approved wording itself names the options.
- **Writing rule (privacy):** title, slug, context and consequences are derived from the approved English wording alone. No reason, example or name is taken from the private decision log or from the French columns. For `G` rows this is mandatory and checked verbatim (AC-4); for `P` rows it applies too.
- `(already published)` rows get no new file.
- No entry of the private forbidden-strings list (`just forbidden-scan`), no personal path, host, domain or name.

**`tools/triage-check.sh <list.md> [--adrs DIR] [--frozen LOG]`** (Bash, prints row numbers and file names only, never decision text):
- table rows are lines starting with `| <number> |`; columns: `#`, date, decision, class, remark, English wording, ADR, OK.
- AC-1: every row has class `P`, `G` or `X` and a non-empty `OK`.
- `--adrs` (AC-2): every `P`/`G` row names an ADR that exists in DIR; every ADR of DIR with `scoping-migration: true` is named by exactly one row; no `X` row names an ADR.
- `--adrs` (AC-4): the English wording of every `G` row appears verbatim in the `## Decision outcome` section of its ADR (whitespace-normalised).
- `--adrs` (AC-5): an ADR with status `superseded by ADR-X` is listed in the `supersedes` of ADR-X (single value or list).
- `--frozen LOG` (AC-7): the log has a line saying it is frozen and pointing to `docs/decisions/`.
- Exit 0 when clean, 1 with one line per problem.

**`just forbidden-scan`**: `git grep -F -i -l -f "${XDG_CONFIG_HOME:-$HOME/.config}/kailos-dev/forbidden-strings"` over tracked and staged files; prints file names (and line numbers) only, never the entry; fails without the list. **`just triage-check *ARGS`** runs `tools/triage-check.sh` with its arguments.

**`supersedes`** (`kailos-spec`): `null`, `ADR-NNNN`, or a list `[ADR-NNNN, ADR-NNNN]` of existing ADRs.

## Final checklist
- [x] Every criterion verified by its command (`/verify`)
- [x] `just ci-local` passes
- [x] `just spec-check` passes, traceability matrix regenerated
- [x] Fresh-context review done (`/review`), findings fixed
- [x] Docs, changelog and affected `docs/architecture/` diagrams updated
- [x] Spec status set to `implemented` after merge
