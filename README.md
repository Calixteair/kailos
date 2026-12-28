# kailOS

*Arch, agent-native.*

## What it is
A modular Hyprland environment installed on top of Arch Linux and CachyOS: a light core everyone gets, optional modules you install only when you need them, and native integration of AI agents (Claude Code, OpenCode, local models) that the system never depends on.

- One-command install after `archinstall` (or on CachyOS), with an installer that is easy to follow.
- A single `kailos` command: modules, themes, transactional updates with snapshots, diagnostics, rollback.
- Light by default: nothing outside the core is installed, and one event-driven daemon (`kailosd`) replaces dozens of polling scripts.
- Works offline, without any AI or subscription; the agent is a module.

## Status
Pre-alpha (phase P1). Nothing is installable yet. Work is driven by specifications: see `specs/`.

## Install
Not available yet. kailOS will ship as signed pacman packages.

## Contributing
Read [`AGENTS.md`](AGENTS.md) first: it holds the rules for every contributor, human or AI. Features start from an approved specification in `specs/`; the method (tiers, gates, labels) is in [`docs/process/README.md`](docs/process/README.md), and every pull request fills in the [pull request template](.github/pull_request_template.md). See also [`CONTRIBUTING.md`](CONTRIBUTING.md), [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md) and, to report a vulnerability, [`SECURITY.md`](SECURITY.md). The architecture is described in [`docs/architecture/README.md`](docs/architecture/README.md).

Prerequisites: `git`, `just` and `podman`. Every check runs in the `kailos-dev` Arch image through rootless podman.

- `just hooks` enables the pre-commit and pre-push hooks.
- `just ci-local` runs every check; it must pass before you push.

## License
Dual-licensed under MIT OR Apache-2.0, at your option: see [`LICENSE-MIT`](LICENSE-MIT) and [`LICENSE-APACHE`](LICENSE-APACHE).
