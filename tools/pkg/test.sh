#!/usr/bin/env bash
# Run the package tests (packaging/tests/*.bats) in a throwaway environment,
# never on the host. Two lanes:
#   vm         a kailos-lab VM (needs /dev/kvm): scenario `packages`
#   container  a fresh Arch container: rootless podman, --rm, the repository
#              files mounted read-only
# Pacman, the keyring and /etc only ever exist in that container or VM. The
# packages and the signed test repository are built first when out/repo/ is
# missing, older than packaging/ or built from another commit than HEAD.
#
# Usage: tools/pkg/test.sh [--lane vm|container] [--repo-setup]
#   --lane         force a lane (default: vm when KVM is usable, else container)
#   --repo-setup   run installer/repo-setup.sh in the container and show what
#                  it wrote (container lane only)
# KAILOS_LAB_KVM_DEVICE overrides the KVM device path and KAILOS_PKG_CONTAINERENV
# the file that marks a container; both exist for the tests.
set -euo pipefail

image="docker.io/library/archlinux:latest"

usage="usage: test.sh [--lane vm|container] [--repo-setup]"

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

# The repository is two levels above this script; no git needed.
script="${BASH_SOURCE[0]}"
case "$script" in
    */*) script_dir="${script%/*}" ;;
    *) script_dir=. ;;
esac
root="$(cd "$script_dir/../.." && pwd)"

# True when the KVM device is a character device, readable and writable.
kvm_usable() {
    local dev="${KAILOS_LAB_KVM_DEVICE:-/dev/kvm}"
    [[ -c "$dev" && -r "$dev" && -w "$dev" ]]
}

# Says so when sources that build.sh packages (from HEAD) have local changes.
warn_uncommitted() {
    command -v git >/dev/null 2>&1 || return 0
    if [[ -n "$(git -C "$root" status --porcelain -- crates packaging installer tools/pkg 2>/dev/null)" ]]; then
        echo "package-test: uncommitted changes are not packaged (build.sh packages HEAD)"
    fi
}

# True when out/repo/ exists, is newer than packaging/ and was built from the
# current HEAD. Without git or without the marker, it is not current.
repo_current() {
    local db="$root/out/repo/kailos.db" marker="$root/out/repo/.source-commit" head
    [[ -f "$db" && -f "$marker" ]] || return 1
    [[ -z "$(find "$root/packaging" -newer "$db" -print -quit)" ]] || return 1
    command -v git >/dev/null 2>&1 || return 1
    head="$(git -C "$root" rev-parse HEAD 2>/dev/null)" || return 1
    [[ -n "$head" && "$(cat "$marker")" == "$head" ]]
}

# Build the packages and the test repository unless out/repo/ is current.
ensure_repo() {
    local db="$root/out/repo/kailos.db"
    warn_uncommitted
    if repo_current; then
        return 0
    fi
    (cd "$root" && tools/dev/run.sh tools/pkg/build.sh)
    [[ -f "$db" ]] || die "out/repo/ is empty: the package build produced nothing"
}

# Container lane: the SPEC-0003 behaviour. $1 = script to run in the container.
container_lane() {
    command -v podman >/dev/null 2>&1 || die "podman not found"
    exec podman run --rm --init \
        --env KAILOS_PKG_TEST=1 \
        --volume "$root/out/repo:/repo:ro" \
        --volume "$root/packaging:/packaging:ro" \
        --volume "$root/installer:/installer:ro" \
        --volume "$root/tools/pkg:/tools-pkg:ro" \
        "$image" bash -c "$1"
}

# VM lane: scenario `packages` through the lab wrapper. Its human output ends
# with `tests: <n>`.
vm_lane() {
    local status=0 count
    log="$(mktemp)"  # global: the EXIT trap runs after this function's locals are gone
    trap 'rm -f "$log"' EXIT
    trap 'exit 130' INT TERM
    "$root/tools/lab/run.sh" run packages | tee "$log" || status=$?
    count="$(sed -n 's/^tests: \([0-9][0-9]*\)$/\1/p' "$log" | tail -n 1)"
    [[ "$status" -eq 0 ]] || exit "$status"
    [[ -n "$count" ]] || die "the VM run succeeded but reported no 'tests: <n>' line; the result cannot be trusted"
    echo "package-test: $count tests passed in a VM"
}

# Sets lane (default chosen from KVM) and repo_setup from the arguments.
parse_args() {
    lane=""
    repo_setup=""
    while [[ $# -gt 0 ]]; do
        case "$1" in
            --lane)
                [[ "${2:-}" == vm || "${2:-}" == container ]] || die "$usage"
                lane="$2"
                shift 2
                ;;
            --repo-setup) repo_setup=1; shift ;;
            *) die "$usage" ;;
        esac
    done
    [[ "$lane" != vm || -z "$repo_setup" ]] || die "--repo-setup runs in the container lane only"
    if [[ -n "$lane" ]]; then
        return 0
    elif [[ -n "$repo_setup" ]]; then
        lane=container
    elif kvm_usable; then
        lane=vm
    else
        echo "package-test: KVM not usable, running in a container"
        lane=container
    fi
}

main() {
    local lane repo_setup
    if [[ -e "${KAILOS_PKG_CONTAINERENV:-/run/.containerenv}" || "${KAILOS_DEV_CONTAINER:-}" == 1 ]]; then
        die "run it on the host: it starts its own container or VM (needs podman)"
    fi
    parse_args "$@"
    ensure_repo
    if [[ "$lane" == vm ]]; then
        vm_lane
    elif [[ -n "$repo_setup" ]]; then
        container_lane "$(repo_setup_script)"
    else
        container_lane "$(tests_script)"
    fi
}

main "$@"
