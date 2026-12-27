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
