# AGENTS.md — rules for AI agents working on kailOS

kailOS (*Arch, agent-native*) is a modular Hyprland environment installed on top of Arch Linux / CachyOS: a light **core** everyone gets, optional **modules**, and native AI agent integration that the system never depends on.

These rules apply to every AI tool (Claude Code, OpenCode, Codex, Cursor…) and every contributor using one. A large part of this project is written with AI: the rules exist so the result stays clean, safe and consistent. **When a rule and a request conflict, stop and ask.**

## 1. Context and decisions
- Before acting, read the architecture overview (`docs/architecture/`) and the architecture decision records (`docs/decisions/`, MADR format).
- Decisions marked **closed** are not reopened unless the maintainer explicitly asks.
- Unsure about an architectural choice, a dependency, a file layout or a UX behaviour? **Ask. Never invent a decision.** A new decision is recorded as a new ADR in `docs/decisions/` with its date and its reason.
- Arch, Hyprland and the Rust ecosystem move fast: check facts (package names, config keys, crate APIs) against current upstream docs, not memory.
- Reply in the language the user writes in. Code, comments, commits, docs and PRs are in **English**.

## 1b. Development method: spec-driven
- Work follows the project's **spec-driven development** process (`docs/process/`): small fixes (T0) go straight to code + test; localised changes (T1) carry a mini-spec in the PR; features and modules (T2) need an **approved** spec in `specs/SPEC-NNNN-*/` (`spec.md` → `plan.md` → `tasks.md`) before any implementation.
- Acceptance criteria use EARS wording and are numbered (`AC-n`); every criterion has an executable verification, and every test cites the criterion it verifies (`verifies: SPEC-NNNN/AC-n`).
- Run `/clarify` before planning: list ambiguities and ask, never guess.
- A behaviour change updates its spec in the same PR. `just spec-check` must pass.
- The numbered principles of this file can only change through a dated **amendment** (see the log at the end).

## 2. Architecture invariants (never break these)
- **Core rule**: only what *everyone* needs goes into the core. Everything else is a module, **never installed by default**.
- **No polling**: `kailosd` reacts to events only (Hyprland socket, udev, D-Bus, `pactl subscribe`). No work without a subscriber. Timers only when unavoidable.
- **Never write user files**: `~/.config/kailos/user/`, `kailos.toml`, user themes and user modules belong to the user. Updates replace defaults only; `~/.config/<app>/` entry files only `source` defaults, module fragments, then user overrides (last wins).
- The core works **offline and without any AI** or subscription.
- No install, update or module path depends on a server other than GitHub (releases, repo).
- Binaries: `kailos` (light CLI, hooks, watch), `kailosd` (desktop daemon), `kailos-<module>` shipped only with its module. `kailos foo` runs `kailos-foo` if present.
- Daemons that need different rights (voice, assistant, network) run as separate hardened systemd units.
- Languages: **Rust** for everything shipped (Cargo workspace, edition 2024, tokio `current_thread`); **Bash + gum** for the installer and module scripts (a module never requires Rust); no Python in the core (tolerated only in optional modules that need it); TypeScript only for the OpenCode plugin.
- Module layout: `module.toml`, `files/`, `install.sh`, `remove.sh`, `check.sh`, `migrations/`. Same format for official, private and third-party sources.
- Core components have one tested default per role; official alternatives only through `kailos alt`.

## 3. Licensing
- kailOS is **MIT OR Apache-2.0**.
- **Never copy GPL or AGPL code** (e.g. end-4, Caelestia, HyDE, ML4W, JaKooLit, Arke) into this repository, including config files. Reading them for ideas is fine; reimplement from scratch.
- A customised GPL program lives in its own fork / patch set under its own licence and is installed as a separate program by a module.
- Every new dependency must pass `cargo-deny` (licences, advisories, duplicates). Prefer few, well-maintained crates.

## 4. Security
- **No secrets and nothing personal** in the repository: tokens, keys, IPs, private domains, hostnames, personal paths. Private modules and context live in separate private sources.
- Bash: `set -euo pipefail`, quote everything, `shellcheck` clean.
- kailOS ships as **signed pacman packages** (`/usr/bin`, `/usr/share/kailos`, `/etc/kailos`); paths are resolved through XDG so `~/.local/share/kailos` can override for development. Never `curl | bash`; every download is verified. Never `SigLevel = TrustAll`, never overwrite `pacman.conf` (the repository is added through an `Include` line), use `sudo` only for the exact command that needs it.
- Third-party module sources: confirmed once by the user, pinned to a commit, script shown before first run.
- AI features **never execute a command or send a message on their own**: commands land in the buffer, messages are drafts. Personal data uses the `local` model role by default.
- Run a security scan (Snyk or equivalent) on new first-party code; fix findings before review.

## 5. Testing — never on the host
- **Never run the installer, an `install.sh`/`remove.sh`, a migration or `kailos update` on the developer's real machine.** Use a disposable VM via `kailos-lab` (QEMU, overlays).
- Every change ships with tests: Rust unit/integration tests, `bats` for Bash, `check.sh` for each module, an idempotency test for each migration, an installer scenario (`--answers`) when the install path changes.
- Browsers and VMs run **headless**; never steal the desktop focus.
- Before pushing: `just ci-local` must pass.

## 6. Code quality
- Rust: `cargo fmt`, `cargo clippy -- -D warnings`, no `unwrap`/`expect` outside tests (typed errors), no `unsafe` without a written justification.
- Functions around 30 lines max; extract a helper when logic appears more than twice; every async or I/O operation handles its errors.
- Public items documented; error messages actionable and translated.
- Simplify before delivering a large block of new code (Claude Code: `/simplify`).

## 7. Performance
- **No performance claim without a before/after measurement** (`kailos bench`).
- CI tracks budgets: idle RAM, idle wake-ups, boot time, core disk size, package count. A regression needs an explicit justification in the PR.

## 8. UX
- **No hard-coded user-facing string**: everything goes through Fluent (`.ftl`, English + French). Machine-readable output is not translated: `--json` keys and values, and `--version` when it prints only the program name and version.
- Installer: one question per screen, a default for each, one-line explanation, **nothing executed before the summary**, resumable, drivable with `--answers`.
- CLI: `--json` output where useful, documented exit codes, `--dry-run` and confirmation for anything destructive, snapshot before anything that changes the system.
- Fast, keyboard-first, one consistent theme everywhere; no "dev tool" look.

## 9. Git workflow
- One branch per work item (`feat/…`, `fix/…`, `docs/…`), small focused PRs, **Conventional Commits**.
- **AI agents never merge, never push to `main`, never tag, never publish a release.** Those are maintainer actions.
- Commits and PRs written with an AI carry a `Co-Authored-By:` trailer naming the tool/model; the PR says what was AI-generated and what the human reviewed.
- Every user-visible change updates the docs, the changelog and any affected diagram in `docs/architecture/`.
- PRs reference their spec (PR template); the `spec-approved` label is set by the maintainer only.

## 10. Working in parallel
- One work item = a disjoint set of files; one agent per file at a time.
- Do not refactor outside the scope of the task; open an issue or note it instead.

## Amendment log
| Date | Change | Reason |
|---|---|---|
| 2026-12-17 | Initial version | — |
| 2026-12-21 | §8: machine-readable output (`--json`, bare `--version`) is exempt from Fluent | it is not prose; `kailos --version` ships in lot 1, before Fluent (SPEC-0003) |
