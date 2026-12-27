# installer

The kailOS installer, written in Bash with gum.

- One question per screen, with a default and a one-line explanation.
- Nothing is executed before the summary.
- Resumable, and drivable with `--answers`.

The installer arrives in later lots.

`repo-setup.sh [--server URL]` adds the signed `[kailos]` pacman repository (`SigLevel = Required TrustedOnly`). It refuses, without changing anything, when `[kailos]` is already defined elsewhere or when the effective result would accept unsigned packages; try it with `just repo-setup`, which runs it in a throwaway container.
