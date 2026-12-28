# Contributing to kailOS

Thank you for your interest. Start with the [`README`](README.md) for what kailOS is and how to run the checks.

- **Rules**: [`AGENTS.md`](AGENTS.md) holds the rules for every contributor. They apply to humans as well, in particular when you use an AI tool.
- **Method**: kailOS is spec-driven; see [`docs/process/`](docs/process/README.md). Small fixes (T0) go straight to code and test, localised changes (T1) carry a mini-spec in the PR, features and modules (T2) need an approved spec in `specs/` first.
- **Before pushing**: `just ci-local` must pass.
- **Commits**: [Conventional Commits](https://www.conventionalcommits.org/), one branch per work item, small focused PRs.
- **AI disclosure**: commits and PRs written with an AI carry a `Co-Authored-By:` trailer naming the tool and model, and the PR says what was AI-generated and what you reviewed.
- **Licence**: kailOS is MIT OR Apache-2.0. By contributing, you license your work under the same terms (inbound = outbound). Never copy GPL or AGPL code.
- **Testing**: never run the installer, an `install.sh`, a migration or an update on your own machine. Use a disposable VM with `kailos-lab` (`just lab`).

Security issues: see [`SECURITY.md`](SECURITY.md). Behaviour in the community: see [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md).
