#!/usr/bin/env bash
# Run the package tests (packaging/tests/*.bats) in a fresh, throwaway Arch
# container: rootless podman, --rm, the repository files mounted read-only.
# Pacman, the keyring and /etc only ever exist inside that container, never on
# the host. Build the packages first (`just packages`).
#
# Usage: tools/pkg/test.sh                run the bats suites
#        tools/pkg/test.sh --repo-setup   run installer/repo-setup.sh in the
#                                         container and show what it wrote
set -euo pipefail

image="docker.io/library/archlinux:latest"

die() { echo "test.sh: $*" >&2; exit 1; }

# Script run inside the container by default: install bats, run the suites.
tests_script() {
    cat <<'INNER'
set -euo pipefail
pacman -Sy --noconfirm --needed bats bats-assert bats-support >/dev/null
bats --print-output-on-failure /packaging/tests
INNER
}

# Script run inside the container by --repo-setup.
repo_setup_script() {
    cat <<'INNER'
set -euo pipefail
/installer/repo-setup.sh --server file:///repo
echo "--- /etc/pacman.conf"
tail -n 3 /etc/pacman.conf
echo "--- /etc/pacman.d/kailos.conf"
cat /etc/pacman.d/kailos.conf
INNER
}

main() {
    local script
    case "${1:-}" in
        '') script="$(tests_script)" ;;
        --repo-setup) script="$(repo_setup_script)" ;;
        *) die "usage: test.sh [--repo-setup]" ;;
    esac
    if [[ -e /run/.containerenv || "${KAILOS_DEV_CONTAINER:-}" == 1 ]]; then
        die "run it on the host: it starts its own container (needs podman)"
    fi
    command -v podman >/dev/null 2>&1 || die "podman not found"
    local root
    root="$(git rev-parse --show-toplevel)"
    [[ -f "$root/out/repo/kailos.db" ]] || die "out/repo/ is empty: run 'just packages' first"
    exec podman run --rm --init \
        --env KAILOS_PKG_TEST=1 \
        --volume "$root/out/repo:/repo:ro" \
        --volume "$root/packaging:/packaging:ro" \
        --volume "$root/installer:/installer:ro" \
        --volume "$root/tools/pkg:/tools-pkg:ro" \
        "$image" bash -c "$script"
}

main "$@"
