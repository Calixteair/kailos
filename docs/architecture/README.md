# kailOS architecture

kailOS (*Arch, agent-native*) is a modular Hyprland environment installed on top of Arch Linux or CachyOS. It ships a light **core** that everyone gets, optional **modules** installed only on demand, and native integration with AI agents that the system never depends on. This section describes the target architecture; features not yet built are described as planned.

| Page | Content |
|---|---|
| [Overview](overview.md) | principles, technical stack, where things live |
| [`kailosd` and binaries](kailosd.md) | Cargo workspace, the desktop daemon, event sources |
| [Modules](modules.md) | module sources, format, lifecycle, the core |
| [Installation](install.md) | installer flow, hardware detection, profiles |
| [Updates](updates.md) | update transaction, channels, user files, migrations |
| [CI and publication](ci.md) | the four CI stages, signed releases |
| [VM test bench](lab.md) | `kailos-lab`: disposable QEMU VMs, images, scenarios, limits |

Decisions are recorded as ADRs in [`../decisions/`](../decisions/); ADR-0009 to ADR-0083 are the scoping decisions taken before the repository existed, migrated with `scoping-migration: true`. Rules for contributors and AI agents are in [`AGENTS.md`](../../AGENTS.md). Each later lot adds its own pages here.
