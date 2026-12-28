# Overview

kailOS is a modular Hyprland environment installed on top of Arch Linux (or CachyOS): a **light core**, **modules** installed only when needed, and **AI agents** integrated natively without ever being required.

## Principles
| Principle | In practice |
|---|---|
| Light | nothing outside the core is installed by default; a single daemon, `kailosd`, with near-zero idle wake-ups |
| Fast, pretty, frictionless | target: opens in under 100 ms (published only with a measurement), keyboard first, one theme everywhere |
| Safe | btrfs and snapper are mandatory; a snapshot before every change; rollback from the boot menu |
| Customisable without breaking | user files are **never** rewritten by an update |
| No AI dependency | the core works offline and without any subscription; the agent is a module |
| Clean | MIT OR Apache-2.0, CI in a VM on every PR, signed releases, published measurements |

## Technical stack
| Area | Choice |
|---|---|
| Base | Arch (and CachyOS), btrfs + snapper, Limine, LUKS recommended |
| Desktop | Hyprland; Waybar first, then Quickshell (planned); fuzzel, swaync, ghostty |
| Shipped code | Rust (Cargo workspace, tokio `current_thread`); Fluent for i18n (`kailos msg`, files in `/usr/share/kailos/locale`) |
| Installer and modules | Bash + gum |
| Distribution | system packages in a GPG-signed pacman repository (`[kailos]`, `[kailos-testing]`) hosted on GitHub Releases |
| Quality | GitHub Actions (KVM VM) plus a self-hosted stage run by the maintainer |
| Language | code and docs in English, interface in English and French |

## Where things live
```mermaid
flowchart LR
  subgraph PC["User machine (kailOS)"]
    direction TB
    U["User"] --> SH["Desktop: Hyprland + bar + widgets"]
    SH <--> D["kailosd (single daemon)"]
    CLI["kailos (CLI)"] <--> D
    MOD["Active modules (API v1)"] --> D
    AG["AI agents (sandboxed)"] -->|"hooks"| CLI
    AG -->|"secret get"| SEC["kailos secret"]
  end
  subgraph GH["GitHub (public)"]
    REPO["kailos repository: specs + code"] --> GA["Actions: tests + KVM VM"]
    GA -->|"tag"| PAC["Signed pacman repository"]
  end
  PAC -->|"pacman -Syu"| PC
  REPO -->|"official modules"| MOD
```

Rules that shape this picture:
- **No install, update or module path depends on a server other than GitHub.** Binaries, installer and modules all come from GitHub releases and the repository.
- **PR code only runs on disposable GitHub runners** without secrets. Anything run on the maintainer's own infrastructure only analyses code, after an explicit go-ahead.
- **Private material never reaches the public repository.** A private module source is a module source like any other, added only on the machines that need it.
- The machine works **offline** and **without AI**; everything else is optional.
