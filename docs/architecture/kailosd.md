# `kailosd` and binaries

One Cargo workspace, shared library crates, and few binaries.

```mermaid
flowchart TB
  subgraph WS["Cargo workspace"]
    direction LR
    C1["kailos-core (config, paths, errors)"]
    C2["kailos-ipc (line-delimited JSON protocol)"]
    C3["kailos-hypr (Hyprland socket)"]
    C4["kailos-theme (minijinja)"]
    C5["kailos i18n module (Fluent)"]
  end
  WS --> B1["kailos: light CLI, hooks, watch, msg"]
  WS --> B2["kailosd: desktop daemon"]
  WS --> B3["kailos-module binaries: one per module, installed with it"]
  WS --> B4["kailos-lab: test bench (development only)"]
```

## The daemon: a single event reader

```mermaid
flowchart LR
  subgraph SRC["Event sources (no polling)"]
    S1["Hyprland socket (windows, workspaces, outputs)"]
    S2["udev (battery, AC, USB)"]
    S3["D-Bus MPRIS (media)"]
    S4["D-Bus NetworkManager"]
    S5["pactl subscribe (sound)"]
    S6["Timers only when unavoidable"]
  end
  SRC --> D["kailosd (tokio current_thread)"]
  D <-->|"Unix socket, line JSON"| K["kailos (CLI, hooks)"]
  D -->|"kailos watch topic"| WB["Bar (JSON on each change, no fork)"]
  D -->|"actions"| H["Hyprland, notifications, themes"]
  D -->|"event bus"| AG["Agents"]
```

## Rules
- `kailos foo` runs `kailos-foo` if present (git style): a module adds commands without touching the core.
- Daemons that need different rights (voice, assistant, network) run as separate hardened systemd units.
- Everything shipped is Rust: `kailosd`, the `kailos` CLI, hooks, bar feeds (`kailos watch`), the theme engine (minijinja templates), menus. The installer and module scripts stay Bash + gum.
- No work without a subscriber: for example the active-window event is ignored when nobody listens.
- One reader of the Hyprland event socket (`socket2`) for all events.
- Timers only when unavoidable; voice on demand.
- Interface: `kailos <domain> <action>` sends a request to the daemon's Unix socket (line-delimited JSON).
- Outside the daemon: hypridle, swaync, swayosd, cliphist, fuzzel and applications.
- The Bash installer calls `kailos msg <id>`: a single source of translations (Fluent files in `/usr/share/kailos/locale/<lang>/`) for Rust and Bash. The language comes from `KAILOS_LANG`, `/etc/kailos/lang`, then the locale variables (ADR-0089).
- Target: near-zero idle wake-ups and a small resident daemon; any figure is published only with a before/after measurement.
