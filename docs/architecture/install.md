# Installation

```mermaid
flowchart TB
  A["Arch USB stick (early phases) or kailOS ISO (planned)"] --> B["archinstall --config kailos.json: LUKS, btrfs, snapper, Limine"]
  B --> C["custom_commands: launches the kailOS installer"]
  C --> I1
  subgraph INST["gum installer (one question per screen, nothing runs before the summary)"]
    I1["1. Language, keyboard"] --> I2["2. [ISO] disk, BitLocker warning"]
    I2 --> I3["3. [ISO] account"]
    I3 --> I4["4. AI assistant: Claude Code / OpenCode / none"]
    I4 --> I5["5. Server? Phone?"]
    I5 --> I6["6. Modules"]
    I6 --> I7["7. Theme with preview"]
    I7 --> I8["8. Summary"]
  end
  I8 --> D["Hardware detection: CPU (v3/v4/znver4 + microcode), GPU, laptop, RAM for zram"]
  D --> E["Install in named steps with a log, resumable after failure"]
  E --> F["Initial snapshot"]
  F --> G["First boot: guided welcome (shortcuts, theme, modules, assistant), replayable"]
```

## Installer principles
- One question per screen, a default for each, every choice explained in one line.
- **Nothing is executed before the summary.**
- Progress in named steps with a log, resumable after a failure; the same installer runs inside the ISO.
- ISO disk step: erase everything or install alongside Windows, BitLocker warning, type a confirmation word to erase.
- End of install: three shortcuts to remember, `kailos help`, `Super+?`.
- archinstall's `custom_commands` is the hook that launches `kailos install`.
- `--answers` drives the same installer without interaction, for `kailos-lab` and CI.
- A "restore a config" option imports a `kailos export` archive.

## Hardware detection
CPU selects the pacman repository level (v3 / v4 / znver4) and microcode; AMD / Intel / Nvidia GPU selects drivers and VA-API; laptop or desktop; NVMe; RAM sets the zram size.

## Profiles (two independent questions)
| Profile | What it enables |
|---|---|
| Machine only | desktop notifications, local agents, local snapshots |
| + remote server | private network, push notifications from the server, agents on the server, backups to the server |
| + Android phone | KDE Connect, screen mirroring, push notifications, session resume over SSH and tmux, optional file transfer |

- A profile enables the `network`, `server` and `phone` modules.
- kailOS does not manage the user's server: a documented `docker compose` example is provided.
- Secure Boot is not touched at install time; an opt-in command is planned for later.
