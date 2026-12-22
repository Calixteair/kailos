# Updates

## What the user sees
1. Once a day, `kailosd` checks for updates (pacman database synced read-only, nothing installed).
2. If something is new: a **bar icon** and a notification with a changelog summary. Nothing installs by itself.
3. The user clicks or runs `kailos update`, sees what will change (packages, kailOS, modules, migrations) and confirms.
4. At the end: a summary, and "reboot advised" if the kernel changed.
5. A problem? `kailos rollback`, or pick the "before" snapshot in the Limine menu.

## The transaction
```mermaid
sequenceDiagram
  actor U as User
  participant K as kailos update
  participant S as snapper
  participant P as pacman (Arch + signed kailos repo) / AUR / flatpak
  participant G as module sources (git)
  U->>K: kailos update
  K->>K: lock, free space, network
  K->>S: "before" snapshot
  K->>P: pacman -Syu: system AND kailOS in one transaction (GPG signatures checked by pacman)
  K->>G: advance private / third-party sources to their new pinned commit
  K->>K: update active modules (dropped files, never user files)
  K->>K: run pending migrations (shown, never silent)
  K->>K: check boot (Limine entries, initramfs)
  K->>S: "after" snapshot
  K-->>U: summary + changelog
  Note over K,S: Failure at any step: stop, clear message, offer to return to the "before" snapshot
```

## Channels
| Channel | Source | For whom |
|---|---|---|
| `stable` (default) | pacman repository `[kailos]` | everyone |
| `beta` | pacman repository `[kailos-testing]` | testers |
| `dev` | packages built from `main` (`just dev` or a local repository) | contributors |

`kailos channel beta` switches channel by editing `/etc/pacman.d/kailos.conf`. A major version (semver) requires explicit confirmation and migration notes.

## What happens to files
| File | On update |
|---|---|
| kailOS defaults (`/usr/share/kailos/`) | replaced by pacman |
| Entry files `~/.config/<app>/` | untouched (they only `source` defaults, module fragments, then user overrides) |
| Overrides in `~/.config/kailos/user/` and `kailos.toml` | **never touched** |
| Apps without include support | merged file **regenerated** from defaults + overrides |
| Renamed or removed setting | migration (shown); `kailos doctor` flags overrides that became useless or conflicting, with the diff |

## Migrations
- One timestamped file per change (`migrations/2027-03-01-rename-binding.sh`), idempotent.
- Per-user state in `~/.local/state/kailos/migrations`; on a fresh install all are marked done.
- Run during `kailos update`, listed beforehand, never silent.
