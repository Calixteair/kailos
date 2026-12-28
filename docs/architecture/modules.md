# Modules

## Where modules come from
```mermaid
flowchart LR
  OFF["Official source: the kailos repository (public, reviewed, signed)"]
  PRIV["Private source (SSH or token)"]
  THIRD["Third-party source: another user's repository"]
  OFF --> CAT["Local catalogue (kailos module list)"]
  PRIV -->|"kailos source add, trust confirmed once, pinned to a commit"| CAT
  THIRD -->|"same, plus the script shown before first run"| CAT
  CAT -->|"kailos module add"| ACT["Module active"]
```

- Everyone installs the main repository; each user may add sources.
- A private source is visible only to whoever has git access to it; no secret lives in a repository.
- All sources use **the same format**, so one template and one verification apply everywhere.
- The public repository will also be a Claude Code plugin marketplace (planned).

## Module format
A module in the repository is a few kilobytes of text; packages are downloaded **only when it is activated**.

```
modules/<name>/
  module.toml   # name, description, pacman/aur/flatpak packages, dependencies, conflicts, kailos-<x> binaries, migrations
  files/        # configs dropped by the linker (defaults, never in user files)
  install.sh    # Bash + gum
  remove.sh
  check.sh      # used by kailos doctor
  migrations/   # timestamped, idempotent
```

## Lifecycle
```mermaid
stateDiagram-v2
  [*] --> Available
  Available --> Installing: kailos module add
  state Installing {
    [*] --> Snapshot
    Snapshot --> Dependencies: resolve dependencies and conflicts
    Dependencies --> Packages: pacman / AUR / flatpak
    Packages --> Files: linker (defaults)
    Files --> Script: install.sh
    Script --> Verify: check.sh
  }
  Installing --> Active: OK
  Installing --> Available: failure, back to the snapshot
  Active --> Active: kailos update (packages + migrations)
  Active --> Removing: kailos module remove
  Removing --> Available: remove.sh, files removed, orphan packages offered
```

## The core
Only what everyone needs goes into the core:
- Hyprland, bar, launcher, terminal, tmux, notification and audio configs;
- theme engine, wallpaper and background;
- power and suspend guard, capture, window management, reload;
- firewall, SSH and lid bootstrap.

The `agent` module brings the Claude Code hooks, sessions, status, the desktop MCP server and the `kailos` skill.

## Planned module families
`agent`, `media` (generic through MPRIS), `voice`, `focus`, `vnc`, `dev`, `gaming`, `performance`, `network`, `server`, `phone`, `messages`, `files`. Module names may change before they are built.
