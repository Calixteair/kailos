---
spec: SPEC-0001
status: approved     # draft | approved (gate 2, maintainer only)
updated: 2026-12-22
---

# Plan — SPEC-0001

## Design

### One toolbox, everywhere
Contributors may develop on another distribution, while every check targets Arch (packages, pacman, shellcheck of Arch scripts). All checks therefore run in **one Arch-based development image**, `kailos-dev`, built from `tools/dev/Containerfile`:

- `rustup` with the toolchain pinned in `rust-toolchain.toml` (stable at the start of P1, raised on purpose), `cargo-deny`, `shellcheck`, `bats`, `gitleaks`, `git`.
- Locally, `just` runs each recipe inside the image with **rootless podman**, mounting the repository and two named volumes (cargo registry, `target/`) so incremental builds stay fast.
- In CI, the same recipes run in the same image. The host needs only `git`, `just` and `podman`.

### Recipes (`justfile`)
| Recipe | Runs |
|---|---|
| `just fmt-check` | `cargo fmt --all --check` |
| `just clippy` | `cargo clippy --workspace --all-targets -- -D warnings` |
| `just test` | `cargo test --workspace`, then `bats tests/` |
| `just shellcheck` | shellcheck on every tracked `*.sh`, `*.bats` and hook |
| `just deny` | `cargo deny check` (licences, advisories, bans, sources) |
| `just secrets` | `gitleaks git` over the full history |
| `just links` | `tools/check-links.sh`: relative Markdown links, reports file:line |
| `just mermaid` | extracts Mermaid blocks from `docs/architecture/` and renders each one with the official `mermaid-cli` image |
| `just ci-local` | all of the above, stops at the first failure, names it |
| `just hooks` | `git config core.hooksPath .githooks` |

`tools/check-links.sh` is a small Bash script rather than lychee: AC-10 only needs relative links, and it must report the line.

### Hooks (`.githooks/`, Bash)
- `pre-commit`: `fmt-check`, `clippy` (only if Rust files are staged) and `shellcheck` on staged files; prints the failing check.
- `pre-push`: reads `$XDG_CONFIG_HOME/kailos-dev/forbidden-strings` (default `~/.config/…`), runs `git grep -F -i -f` on every outgoing commit, blocks and names commit and file. If the list does not exist, warns and lets the push through (contributors have no list; CI runs gitleaks for everyone).

### CI stage 2 (`.github/workflows/ci.yml`)
- Triggers: `pull_request` and `push` on `main`. **Never `pull_request_target`.** Top-level `permissions: contents: read`; no `secrets.` reference anywhere.
- Job `checks`: builds or pulls `kailos-dev`, runs `just ci-local` without the VM part, with `fetch-depth: 0` for gitleaks.
- Workflow `mermaid.yml` (separate file, so the `paths` filter applies): runs only when `docs/**` or the Mermaid tooling changes.

### Workspace and layout
- Virtual workspace `Cargo.toml` (edition 2024, `resolver = "3"`, shared `[workspace.lints]` denying `unwrap_used`, `expect_used` and `unsafe_code` outside tests).
- A workspace needs one member to build: `crates/kailos/` holds the CLI crate with `--version` only. SPEC-0003 packages it (its AC-8 verifies the output).
- `core/`, `modules/`, `installer/` each get a short `README.md` stating their role (git keeps no empty directory).
- `deny.toml`: licence allowlist (Q-B: permissive licences + MPL-2.0), deny unknown registries and git sources, deny duplicates as warnings.

### Public architecture (`docs/architecture/`)
`README.md` plus `overview`, `kailosd`, `modules`, `install`, `updates`, `ci` (Q-C), translated to English and scrubbed from the private scoping notes, then checked by `just links`, `just mermaid` and the pre-push list before commit.

## Files touched
| Path | Change | Notes |
|---|---|---|
| `LICENSE-MIT`, `LICENSE-APACHE` | new | standard texts, copyright "kailOS contributors" |
| `README.md` | edit | already matches AC-2; licence section links the files |
| `CHANGELOG.md` | new | Keep a Changelog format, `Unreleased` section |
| `Cargo.toml`, `rust-toolchain.toml`, `deny.toml`, `rustfmt.toml`, `clippy.toml` | new | `clippy.toml` allows `unwrap`/`expect` in tests only |
| `crates/kailos/{Cargo.toml,src/main.rs}` | new | `--version` only |
| `core/README.md`, `modules/README.md`, `installer/README.md` | new | |
| `justfile` | new | |
| `tools/dev/Containerfile`, `tools/dev/run.sh` | new | `run.sh` = podman wrapper used by `just` |
| `tools/check-links.sh`, `tools/check-mermaid.sh`, `tools/shellcheck.sh`, `tools/precommit-checks.sh` | new | the last two are helpers shared by `just` and the pre-commit hook |
| `.githooks/pre-commit`, `.githooks/pre-push` | new | |
| `.github/workflows/ci.yml`, `.github/workflows/mermaid.yml` | new | |
| `.gitleaks.toml` | new | default rules + allowlist for test fixtures |
| `docs/architecture/{README,overview,kailosd,modules,install,updates,ci}.md` | new | Q-C |
| `tests/repo/*.bats`, `tests/hooks/*.bats`, `tests/ci/*.bats`, `tests/fixtures/` | new | |

About 25 files, mostly short configuration; the code is in the hooks and two scripts. Within the spirit of the size rule (one subject).

## Decisions to record
- ADR: all checks run in one Arch development image with rootless podman (Q-A).
- ADR: dependency licence allowlist (Q-B).
- ADR: Mermaid validation tool (Q-D).

## Risks
| Risk | Mitigation |
|---|---|
| Host lacks `just` and `podman` | one-time install through the distribution package manager; documented in the Contributing section of the README |
| Container start slows the pre-commit hook | named volumes for cargo and `target/`; clippy only when Rust files are staged; measure, budget 10 s |
| Private repository (at the time, 2026-12): limited CI minutes | cache the image layer and cargo; `mermaid` job only on `docs/**`; repository goes public at the end of lot 1 |
| Rolling Arch image breaks a check overnight | image rebuilt weekly and on `tools/dev/**` change; toolchain pinned by `rust-toolchain.toml` |
| `gitleaks` false positives on fixtures | fixtures listed in `.gitleaks.toml` allowlist, nothing else |
| Architecture translation leaks private context | pre-push forbidden list + gitleaks + maintainer review in the PR |

## Verification
| Criterion | Kind | Verification |
|---|---|---|
| AC-1 | bats | `tests/repo/layout.bats` — required files and directories exist |
| AC-2 | bats | `tests/repo/readme.bats` — five headings present, in order |
| AC-3 | command | `just clippy` exits 0 in CI on a clean checkout |
| AC-4 | bats | `tests/ci/ci-local.bats` — real `just ci-local` with stub tools: order of the eight checks, each failure named, later checks skipped, clean run exits 0 (stubs avoid re-running bats recursively); real failures are covered by `tests/ci/deny.bats`, `tests/ci/secrets.bats`, `tests/repo/links.bats`, `tests/hooks/pre-commit.bats` |
| AC-5 | bats | `tests/hooks/pre-commit.bats` — temporary repo, staged fmt / clippy / shellcheck failure, commit refused, check named |
| AC-6 | bats | `tests/ci/workflows.bats` — no `pull_request_target`, `permissions: contents: read`, no `secrets.` in any workflow |
| AC-7 | bats + command | `tests/repo/architecture.bats` (overview exists, English headings) and `just mermaid` exits 0 |
| AC-8 | bats | `tests/ci/secrets.bats` — fixture repo with a fake token in an old commit, `just secrets` fails and names commit and file |
| AC-9 | bats | `tests/hooks/pre-push.bats` — temporary `XDG_CONFIG_HOME` list, outgoing commit with an entry, push refused, commit and file named; no list → warning, push allowed |
| AC-10 | bats | `tests/repo/links.bats` — fixture with a broken relative link, `just links` fails with file:line |

## Choices made before gate 2
| # | Choice | Decision (2026-12-21) |
|---|---|---|
| Q-A | Where checks run | One Arch image `kailos-dev`, rootless podman, locally and in CI: one source of truth, tests the real target, no root daemon, unchanged after the switch to kailOS. |
| Q-B | Dependency licences accepted | MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unicode-3.0, MPL-2.0 (file-level copyleft); everything else refused, exceptions only through an ADR. |
| Q-C | Scope of `docs/architecture/` in lot 1 | `README.md` overview plus six pages with their diagrams: `overview`, `kailosd`, `modules`, `install`, `updates`, `ci`; other pages arrive with the lot that builds them. |
| Q-D | Mermaid validation | Official `mermaid-cli` container image (same grammar as GitHub rendering), CI job only on `docs/**`, local `just mermaid` on demand. |
