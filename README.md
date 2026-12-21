# kailOS

*Arch, agent-native.*

## What it is
A modular Hyprland environment installed on top of Arch Linux and CachyOS: a light core everyone gets, optional modules you install only when you need them, and native integration of AI agents (Claude Code, OpenCode, local models) that the system never depends on.

- One-command install after `archinstall` (or on CachyOS), with an installer that is easy to follow.
- A single `kailos` command: modules, themes, transactional updates with snapshots, diagnostics, rollback.
- Light by default: nothing outside the core is installed, and one event-driven daemon (`kailosd`) replaces dozens of polling scripts.
- Works offline, without any AI or subscription; the agent is a module.

## Status
Early development (phase P1). Nothing is installable yet. Work is driven by specifications: see `specs/`.

## Install
Not available yet. kailOS will ship as signed pacman packages.

## Contributing
Read `AGENTS.md` first: it holds the rules for every contributor, human or AI. Features start from an approved specification in `specs/`.

## License
Dual-licensed under MIT OR Apache-2.0, at your option.
