# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- Repository skeleton and licences (MIT OR Apache-2.0).
- Cargo workspace and `kailos --version`.
- `just` tasks and the `kailos-dev` Arch check image.
- Pre-commit and pre-push hooks.
- Stage 2 CI.
- Public architecture overview in `docs/architecture/`.
- Spec-driven method tooling: `kailos-spec`, `just spec-check`, pull request gates, agent hook, skills and `docs/process/`.
- Signed pacman packages `kailos` and `kailos-keyring`, a signed test repository, `installer/repo-setup.sh` and the release workflow; the kailOS release public key (primary `85E5 DDC2 2235 A81A 3DBE  97E7 0B68 2A3E C8A0 207F`).
- `kailos-lab`, a disposable QEMU/KVM VM test bench driven from the command line (`just lab`): checked Arch images refreshed weekly, snapshots, TOML scenarios, resource limits; no window, nothing runs on the host but podman.
- `kailos-lab` scenario `hyprland`: a Hyprland session on a virtual display, with a headless fallback (`vkms`) and a screenshot checked as not uniform.
- Package tests run in a VM when KVM is usable (`just package-test --lane vm|container`), with the container as fallback.
- Scenario features: `[vm] display` and `run --no-display`, step `else`, `report`, `pull`, `check = "not_uniform"`, directories in `push`; versioned ready images with an 8 GiB root disk.
- ADR-0009 to ADR-0083: the scoping decisions migrated to public ADRs (`scoping-migration: true`); `tools/triage-check.sh`, `just triage-check` and `just forbidden-scan`; an ADR may supersede several ADRs (`supersedes: [ADR-a, ADR-b]`).
- `kailos msg <id>` and translated messages (English and French, Fluent files installed under `/usr/share/kailos/locale`); language from `KAILOS_LANG`, `/etc/kailos/lang` or the locale variables (ADR-0089).
- `SECURITY.md`, `CONTRIBUTING.md` and `CODE_OF_CONDUCT.md` for the public repository.

### Changed
- AGENTS.md amendment: the maintainer may delegate the merge and the `spec-approved` label to an agent in writing, under conditions (C-46, C-49, ADR-0084).

### Fixed
- `just lab` and `just package-test` arguments were split again by the shell (`just lab exec vm -- sh -c 'a; b'` ran `b` on the host); `just` now passes them intact.
