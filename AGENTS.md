# AGENTS.md — rules for AI agents working on kailOS

kailOS (*Arch, agent-native*) is a modular Hyprland environment installed on top of Arch Linux / CachyOS: a light **core** everyone gets, optional **modules**, and native AI agent integration that the system never depends on.

These rules apply to every AI tool (Claude Code, OpenCode, Codex, Cursor…) and every contributor using one. A large part of this project is written with AI: the rules exist so the result stays clean, safe and consistent. **When a rule and a request conflict, stop and ask.**

## 1. Context and decisions
- **C-1** Before acting, read the architecture overview (`docs/architecture/`) and the architecture decision records (`docs/decisions/`, MADR format).
- **C-2** Decisions marked **closed** are not reopened unless the maintainer explicitly asks.
- **C-3** Unsure about an architectural choice, a dependency, a file layout or a UX behaviour? **Ask. Never invent a decision.** A new decision is recorded as a new ADR in `docs/decisions/` with its date and its reason.
- **C-4** Arch, Hyprland and the Rust ecosystem move fast: check facts (package names, config keys, crate APIs) against current upstream docs, not memory.
- **C-5** Reply in the language the user writes in. Code, comments, commits, docs and PRs are in **English**.

## 1b. Development method: spec-driven
- **C-6** Work follows the project's **spec-driven development** process ([docs/process/](docs/process/README.md)): small fixes (T0) go straight to code + test; localised changes (T1) carry a mini-spec in the PR; features and modules (T2) need an **approved** spec in `specs/NNNN-slug/` (`spec.md` → `plan.md` → `tasks.md`) before any implementation.
- **C-7** Acceptance criteria use EARS wording and are numbered (`AC-n`); every criterion has an executable verification, and every test cites the criterion it verifies (`verifies: SPEC-NNNN/AC-n`).
- **C-8** Run `/clarify` before planning: list ambiguities and ask, never guess.
- **C-9** A behaviour change updates its spec in the same PR. `just spec-check` must pass; it also runs in `just ci-local`.
- **C-10** The numbered principles of this file can only change through a dated **amendment** (see the log at the end).

## 2. Architecture invariants (never break these)
- **C-11** **Core rule**: only what *everyone* needs goes into the core. Everything else is a module, **never installed by default**.
- **C-12** **No polling**: `kailosd` reacts to events only (Hyprland socket, udev, D-Bus, `pactl subscribe`). No work without a subscriber. Timers only when unavoidable.
- **C-13** **Never write user files**: `~/.config/kailos/user/`, `kailos.toml`, user themes and user modules belong to the user. Updates replace defaults only; `~/.config/<app>/` entry files only `source` defaults, module fragments, then user overrides (last wins).
- **C-14** The core works **offline and without any AI** or subscription.
- **C-15** No install, update or module path depends on a server other than GitHub (releases, repo).
- **C-16** Binaries: `kailos` (light CLI, hooks, watch), `kailosd` (desktop daemon), `kailos-<module>` shipped only with its module. `kailos foo` runs `kailos-foo` if present.
- **C-17** Daemons that need different rights (voice, assistant, network) run as separate hardened systemd units.
- **C-18** Languages: **Rust** for everything shipped (Cargo workspace, edition 2024, tokio `current_thread`); **Bash + gum** for the installer and module scripts (a module never requires Rust); no Python in the core (tolerated only in optional modules that need it); TypeScript only for the OpenCode plugin.
- **C-19** Module layout: `module.toml`, `files/`, `install.sh`, `remove.sh`, `check.sh`, `migrations/`. Same format for official, private and third-party sources.
- **C-20** Core components have one tested default per role; official alternatives only through `kailos alt`.

## 3. Licensing
- **C-21** kailOS is **MIT OR Apache-2.0**.
- **C-22** **Never copy GPL or AGPL code** (e.g. end-4, Caelestia, HyDE, ML4W, JaKooLit, Arke) into this repository, including config files. Reading them for ideas is fine; reimplement from scratch.
- **C-23** A customised GPL program lives in its own fork / patch set under its own licence and is installed as a separate program by a module.
- **C-24** Every new dependency must pass `cargo-deny` (licences, advisories, duplicates). Prefer few, well-maintained crates.

## 4. Security
- **C-25** **No secrets and nothing personal** in the repository: tokens, keys, IPs, private domains, hostnames, personal paths. Private modules and context live in separate private sources.
- **C-26** Bash: `set -euo pipefail`, quote everything, `shellcheck` clean.
- **C-27** kailOS ships as **signed pacman packages** (`/usr/bin`, `/usr/share/kailos`, `/etc/kailos`; plus files named `kailos*` in the directories a system mechanism reads, such as systemd units and drop-ins, `/etc/profile.d` and Wayland session files, never a file owned by another package); paths are resolved through XDG so `~/.local/share/kailos` can override for development. Never `curl | bash`; every download is verified. Never `SigLevel = TrustAll`, never overwrite `pacman.conf` (the repository is added through an `Include` line), use `sudo` only for the exact command that needs it.
- **C-28** Third-party module sources: confirmed once by the user, pinned to a commit, script shown before first run.
- **C-29** AI features **never execute a command or send a message on their own**: commands land in the buffer, messages are drafts. Personal data uses the `local` model role by default.
- **C-30** Run a security scan (Snyk or equivalent) on new first-party code; fix findings before review.

## 5. Testing — never on the host
- **C-31** **Never run the installer, an `install.sh`/`remove.sh`, a migration or `kailos update` on the developer's real machine.** Use a disposable VM via `kailos-lab` (QEMU, overlays).
- **C-32** Every change ships with tests: Rust unit/integration tests, `bats` for Bash, `check.sh` for each module, an idempotency test for each migration, an installer scenario (`--answers`) when the install path changes.
- **C-33** Browsers and VMs run **headless**; never steal the desktop focus.
- **C-34** Before pushing: `just ci-local` must pass.

## 6. Code quality
- **C-35** Rust: `cargo fmt`, `cargo clippy -- -D warnings`, no `unwrap`/`expect` outside tests (typed errors), no `unsafe` without a written justification.
- **C-36** Functions around 30 lines max; extract a helper when logic appears more than twice; every async or I/O operation handles its errors.
- **C-37** Public items documented; error messages actionable and translated.
- **C-38** Simplify before delivering a large block of new code (Claude Code: `/simplify`).

## 7. Performance
- **C-39** **No performance claim without a before/after measurement** (`kailos bench`).
- **C-40** CI tracks budgets: idle RAM, idle wake-ups, boot time, core disk size, package count. A regression needs an explicit justification in the PR.

## 8. UX
- **C-41** **No hard-coded user-facing string**: everything goes through Fluent (`.ftl`, English + French). Machine-readable output is not translated: `--json` keys and values, and `--version` when it prints only the program name and version. Development tools that are never shipped (`kailos-spec`, `tools/`) are exempt and speak English only.
- **C-42** Installer: one question per screen, a default for each, one-line explanation, **nothing executed before the summary**, resumable, drivable with `--answers`.
- **C-43** CLI: `--json` output where useful, documented exit codes, `--dry-run` and confirmation for anything destructive, snapshot before anything that changes the system.
- **C-44** Fast, keyboard-first, one consistent theme everywhere; no "dev tool" look.

## 9. Git workflow
- **C-45** One branch per work item (`feat/…`, `fix/…`, `docs/…`), small focused PRs, **Conventional Commits**.
- **C-46** **AI agents never push to `main`, never tag, never publish a release.** They merge only when the maintainer has delegated it in writing, after green CI and two independent agent reviews; otherwise merging is a maintainer action.
- **C-47** Commits and PRs written with an AI carry a `Co-Authored-By:` trailer naming the tool/model; the PR says what was AI-generated and what the human reviewed.
- **C-48** Every user-visible change updates the docs, the changelog and any affected diagram in `docs/architecture/`.
- **C-49** PRs reference their spec (PR template); the `spec-approved` label is set by the maintainer, or by an agent under the written delegation of C-46.

## 10. Working in parallel
- **C-50** One work item = a disjoint set of files; one agent per file at a time.
- **C-51** Do not refactor outside the scope of the task; open an issue or note it instead.

## 11. Method steps
For tools other than Claude Code. Claude Code runs the same steps as skills in `.claude/skills/<step>/SKILL.md`; other tools follow the skill file as a plain checklist. Guide: [docs/process/](docs/process/README.md).

| Step | Purpose | Input | Output | Approved by |
|---|---|---|---|---|
| `/spec` | Write the one-page spec of a T2 change | the idea or issue | `specs/NNNN-slug/spec.md`, status `draft` | maintainer (gate 1) |
| `/clarify` | List ambiguities as questions with options | a `draft` spec | answers dated in Open questions, status `clarified` | maintainer answers |
| `/plan` | Design the how, with one verification per criterion | an `approved` spec | `plan.md`, status `draft` | maintainer (gate 2) |
| `/tasks` | Split the plan into batches with disjoint files | an approved plan | `tasks.md` | maintainer reads |
| `/implement` | Build one batch, tests citing criteria | `tasks.md` | code and tests in the owned files | review, then maintainer (gate 3) |
| `/verify` | Run each criterion's verification | spec and plan | table criterion, command, result | maintainer reads |
| `/review` | Review in a fresh context | spec, plan and diff only | findings: severity, `file:line`, scenario, fix | maintainer decides |

Skill files: `.claude/skills/spec/`, `clarify/`, `plan/`, `tasks/`, `implement/`, `verify/`, `review/`.

## Amendment log
| Date | Change | Reason |
|---|---|---|
| 2026-12-17 | Initial version | — |
| 2026-12-21 | §8: machine-readable output (`--json`, bare `--version`) is exempt from Fluent | it is not prose; `kailos --version` ships in lot 1, before Fluent (SPEC-0003) |
| 2026-12-22 | Principles of sections 1 to 10 numbered `C-n`, one per bullet; IDs are never renumbered and a new principle takes the next number | `kailos-spec` must detect a principle changed without an amendment (SPEC-0002) |
| 2026-12-22 | §8: development tools that are never shipped (`kailos-spec`, `tools/`) are exempt from Fluent and speak English only | they are not user-facing; translating them has no reader (SPEC-0002) |
| 2026-12-22 | §1b: spec path fixed to `specs/NNNN-slug/`, `docs/process/` linked, `just spec-check` also runs in `just ci-local`; new section 11 describing the method steps | the path did not match the repository; other AI tools need the steps (SPEC-0002) |
| 2026-12-28 | §9: the maintainer may delegate the merge and the `spec-approved` label to an agent in writing (C-46, C-49); push to `main`, tags and releases stay maintainer actions | autonomous work on the maintainer's request; delegated merges require green CI and two independent agent reviews (ADR-0084) |
| 2026-12-28 | §3: C-22 example list trimmed to well-known public GPL projects | an example that is not a verifiable public project helps no reader |
| 2026-12-28 | §4: C-27 also allows files named `kailos*` in directories read by a system mechanism (systemd units and drop-ins, `/etc/profile.d`, Wayland sessions), never another package's file | the installer needs a login hook and a greetd configuration (SPEC-0010, SPEC-0012), `kailosd` will need units (ADR-0087) |
| 2026-12-28 | §3: C-22 example restored (Arke, AGPL-3.0, github.com/Koimsurai/Arke) | the previous amendment removed it by mistake: it is a public AGPL project |
