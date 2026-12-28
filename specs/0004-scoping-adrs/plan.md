---
spec: SPEC-0004
status: approved     # draft | approved (gate 2, maintainer only)
updated: 2026-12-28
---

# Plan — SPEC-0004

## Design

### Order and prerequisites
1. **SPEC-0002 merged first**: AC-3 needs `just spec-check` and its ADR rules (`scoping-migration: true` exempts an ADR from the orphan rule).
2. **Triage list completed and approved** (AC-1), in the private scoping repository. The list already classifies each decision (`P` public, `G` generic, `X` private). Before migration the agent adds, for every `P` and `G` row, the **English wording** that will go public, and an empty `ADR` column. The maintainer then fills `OK` on every row. No ADR is written for a row without `OK`.

### Triage format check (public script, private data)
`tools/triage-check.sh <triage-list.md> [--adrs docs/decisions]`, Bash. It never prints decision text, only row numbers:
- every row has a class in `P/G/X` (= `public/generic/private`) and a non-empty `OK` (AC-1);
- with `--adrs`: every `P`/`G` row names an existing ADR, every ADR with `scoping-migration: true` is named by exactly one row, no `X` row has an ADR (AC-2);
- every `G` row's English wording appears verbatim in its ADR's decision section (AC-4).
The list stays private. The script is generic and tested on a synthetic list.

### Writing the ADRs
- One file per `P`/`G` row: `docs/decisions/NNNN-<slug>.md`. Numbers continue after the last existing ADR, in chronological order of the original decisions (Q-B).
- Header: `status: accepted` (or `superseded by ADR-NNNN`), `date:` the original decision date, `decision-makers: calixteair`, `specs: []` (or the specs that later relied on it), `scoping-migration: true`, `supersedes:` when it replaced an earlier decision (AC-3, AC-5).
- Body: short migrated form (Q-A). Context, Decision outcome, Consequences. Considered options only when the scoping recorded them; nothing is invented after the fact. A `G` ADR contains only its approved English wording as the decision, plus neutral context (AC-4).
- Superseded chains: both ends are written in the same batch so the links are checked together (AC-5).
- Agents write batches by theme with disjoint files (vision and base, architecture and languages, install and updates, agents, CI and quality, method), with the triage row as their only source for `G` rows.

### Leak checks (AC-6)
- `just forbidden-scan` (new, host only): `git grep -F -i -f "$XDG_CONFIG_HOME/kailos-dev/forbidden-strings"` over tracked and staged files, prints file and line, never the entry; refuses to run without the list.
- The pre-push hook (SPEC-0001 AC-9) and gitleaks in CI stay in place.
- Maintainer review of the PR focuses on `G` ADRs.

### Freezing the scoping log (AC-7)
After the merge, the private decision log gets a header line: frozen on the merge date, new decisions are ADRs in `docs/decisions/`. This edit is made in the private repository and checked by `tools/triage-check.sh --frozen <log>` (header present and pointing to `docs/decisions/`).

## Files touched
| Path | Change | Notes |
|---|---|---|
| `docs/decisions/NNNN-*.md` | new | one per approved `P`/`G` row (75 written; five approved rows point to ADRs published earlier) |
| `tools/triage-check.sh` | new | |
| `crates/kailos-spec/src/adr.rs`, `docs/decisions/_template.md` | edit | `supersedes` accepts a list (amended 2026-12-28: one decision replaces two earlier ones) |
| `docs/architecture/ci.md`, `docs/architecture/README.md` | edit | aligned with the migrated decisions (amended 2026-12-28) |
| `tests/decisions/triage-check.bats`, `tests/decisions/fixtures/` | new | synthetic triage list and ADRs |
| `justfile` | edit | `forbidden-scan`, `triage-check` |
| `CHANGELOG.md` | edit | |
| private: triage list, decision log | edit | English wording + `ADR` column; frozen header (not in this repository) |

Many files but one subject, and each ADR is a short, mechanical translation of a row the maintainer approved.

## Decisions to record
- None: the migration applies decisions already taken; the choices below are local to this spec.

## Risks
| Risk | Mitigation |
|---|---|
| A `G` wording still reveals private context once translated | English wording approved row by row before writing; `just forbidden-scan`; pre-push |
| 80 files are tiring to review | `P` rows are plain translations already approved; review focuses on `G` rows and superseded chains; `triage-check.sh` does the counting |
| ADR numbers collide with ADRs added meanwhile by SPEC-0002 or SPEC-0003 | numbers assigned at the start of the implementation, after rebasing on `main` |
| An agent paraphrases beyond the approved wording | `triage-check.sh` requires the verbatim `G` wording; reviewer agent compares each ADR to its row |

## Verification
| Criterion | Kind | Verification |
|---|---|---|
| AC-1 | command + bats | `tools/triage-check.sh <private list>` exits 0 (maintainer machine); `tests/decisions/triage-check.bats` — row without class or without `OK` fails |
| AC-2 | command + bats | `tools/triage-check.sh <list> --adrs docs/decisions`; bats — missing ADR, extra migrated ADR, ADR for an `X` row each fail |
| AC-3 | command | `just spec-check` passes (SPEC-0002 rules on every ADR header, `scoping-migration: true`); `triage-check.sh --adrs` checks that the row date equals the ADR `date:` |
| AC-4 | command + bats | `triage-check.sh --adrs` verbatim check; bats — altered wording fails |
| AC-5 | bats | `tests/decisions/triage-check.bats` — superseded ADR without matching `supersedes` on the replacing ADR fails (rule implemented in `triage-check.sh`) |
| AC-6 | command | `just forbidden-scan` exits 0 on the maintainer machine; pre-push hook on the push |
| AC-7 | command | `tools/triage-check.sh <list> --frozen <private log>` exits 0 after the merge |

## Choices to confirm at gate 2
Recommended options are written into the design above; merging this plan confirms them.

| # | Choice | Recommended | Alternative |
|---|---|---|---|
| Q-A | Form of migrated ADRs | short form (context, decision, consequences; options only if recorded at the time) | full MADR (options would have to be reconstructed, which is inventing) |
| Q-B | Numbering | continue after the last ADR, chronological order of the original decisions | a reserved block (e.g. 0100+) for migrated decisions |
| Q-C | Pull requests | one PR for the whole migration, rows pre-approved | one PR per theme (six smaller reviews) |
| Q-D | Generic wording language | English wording added to the triage list and approved with the row | approve the French wording, agent translates (the published text is then not the approved text) |
