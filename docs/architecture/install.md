# Installation

```mermaid
flowchart TB
  A["Arch USB stick (early phases) or kailOS ISO (planned)"] --> K["Trust the kailOS key (GitHub, full fingerprint), install the live launcher"]
  K --> L["Live launcher: language, disk, erase confirmation, encryption and passphrase"]
  L --> B["archinstall menu, pre-filled: LUKS, btrfs, snapper, Limine; account and passwords"]
  B --> C["custom_commands: kailOS repository and key, installer started at login until finished"]
  C --> R["Reboot, login on the console"]
  R --> I1
  subgraph INST["gum installer (one question per screen, nothing runs before the summary)"]
    I1["1. Language"] --> I2["2. [ISO] disk, BitLocker warning"]
    I2 --> I3["3. [ISO] account"]
    I3 --> I4["4. AI assistant: Claude Code / OpenCode / none"]
    I4 --> I5["5. Server? Phone?"]
    I5 --> I6["6. Modules"]
    I6 --> I7["7. Theme with preview"]
    I7 --> I8["8. Summary, including the GPU drivers detected"]
  end
  I8 --> E["Snapshot, install in named steps with a log, resumable after failure, final snapshot"]
  E --> G["First boot: guided welcome (shortcuts, theme, modules, assistant), replayable"]
```

## Installer principles
- One question per screen, a default for each, every choice explained in one line.
- **Nothing is executed before the summary.**
- Progress in named steps with a log, resumable after a failure; the same installer runs inside the ISO.
- ISO disk step: erase everything or install alongside Windows, BitLocker warning, type a confirmation word to erase.
- End of install: three shortcuts to remember, `kailos help`, `Super+?`.
- archinstall's `custom_commands` only prepare the installed system; the kailOS installer starts at each login on a local console until it has finished and checks its preconditions first (ADR-0086).
- The kailOS key is trusted once from GitHub, locked by its full fingerprint (ADR-0085).
- `--answers` drives the same installer without interaction, for `kailos-lab` and CI.
- A "restore a config" option imports a `kailos export` archive.

## Hardware detection
archinstall installs the CPU microcode and zram; the kailOS installer detects the GPU (AMD / Intel / Nvidia) and adds drivers and VA-API, shown in the summary. Repository levels (v3 / v4 / znver4) and laptop tuning belong to the `performance` module.

## Profiles (two independent questions)
| Profile | What it enables |
|---|---|
| Machine only | desktop notifications, local agents, local snapshots |
| + remote server | private network, push notifications from the server, agents on the server, backups to the server |
| + Android phone | KDE Connect, screen mirroring, push notifications, session resume over SSH and tmux, optional file transfer |

- A profile enables the `network`, `server` and `phone` modules.
- kailOS does not manage the user's server: a documented `docker compose` example is provided.
- Secure Boot is not touched at install time; an opt-in command is planned for later.
