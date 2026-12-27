#!/usr/bin/env bash
# Run kailos-lab, the disposable VM test bench, inside its long-lived container.
# The host needs only podman and access to /dev/kvm: nothing runs on the host.
#
# Usage: run.sh [--build]            build the lab image (and kailos-dev if missing)
#        run.sh --reset              remove the container and its volumes (data, caches)
#        run.sh --run <cmd> [args]   run any command in the container (used by
#                                    `just lab-test`), kailos-lab on its PATH
#        run.sh <kailos-lab args>    run kailos-lab; exit code = its exit code
#
# The binary is built in the container from the read-only repository at /repo
# (`cargo build --release`, target dir in the kailos-lab-target volume, so the
# repository stays untouched); cargo's no-op rebuild keeps it current.
# The container stops when no VM exists any more (checked after `rm`, `run`,
# `smoke` and `--run`); the next call starts it again.
# KAILOS_LAB_KVM_DEVICE overrides the KVM device path; it exists for the tests.
set -euo pipefail

die() { echo "run.sh: $1" >&2; exit "${2:-1}"; }

container=kailos-lab
data_volume=kailos-lab-data
target_volume=kailos-lab-target
cargo_volume=kailos-lab-cargo
cargo_git_volume=kailos-lab-cargo-git
target_dir=/cache/target

# The repository is two levels above this script; no git needed.
script="${BASH_SOURCE[0]}"
case "$script" in
    */*) script_dir="${script%/*}" ;;
    *) script_dir=. ;;
esac
root="$(cd "$script_dir/../.." && pwd)"

command -v podman >/dev/null 2>&1 \
    || die "podman not found; install it (for example 'sudo apt install podman' or 'sudo pacman -S podman')"

reset() {
    podman rm --force --time 0 "$container" >/dev/null
    podman volume rm --force "$data_volume" "$target_volume" "$cargo_volume" "$cargo_git_volume" >/dev/null
}

# Exits 125 unless the KVM device exists and is readable and writable.
check_kvm() {
    local dev="${KAILOS_LAB_KVM_DEVICE:-/dev/kvm}"
    if [[ ! -e "$dev" ]]; then
        die "$dev not found: enable virtualization (VT-x/AMD-V) in the firmware and load the kvm_intel or kvm_amd module" 125
    fi
    if [[ ! -r "$dev" || ! -w "$dev" ]]; then
        die "no read/write access to $dev: add yourself to the kvm group ('sudo usermod -aG kvm \$USER', then log in again) or grant an ACL ('sudo setfacl -m u:\$USER:rw $dev')" 125
    fi
}

# Value of key $1 in the [limits] table of lab/lab.toml, else default $2.
limit() {
    local value=""
    if [[ -f "$root/lab/lab.toml" ]]; then
        value="$(awk -v key="$1" '
            /^[[:space:]]*\[/ { in_limits = ($0 ~ /^[[:space:]]*\[limits\][[:space:]]*(#.*)?$/); next }
            in_limits && $0 ~ "^[[:space:]]*" key "[[:space:]]*=" {
                sub(/^[^=]*=[[:space:]]*/, ""); sub(/[[:space:]]*(#.*)?$/, ""); print; exit
            }
        ' "$root/lab/lab.toml")"
    fi
    value="${value:-$2}"
    [[ "$value" =~ ^[1-9][0-9]*$ ]] || die "lab/lab.toml: [limits] $1 must be a positive integer, got '$value'" 125
    printf '%s' "$value"
}

# Same tag as tools/dev/run.sh, so the lab image derives from the image that
# `just image` built.
dev_image() {
    local hash
    hash="$(cat "$root/tools/dev/Containerfile" "$root/rust-toolchain.toml" | sha256sum | cut -c1-12)"
    printf 'localhost/kailos-dev:%s-%s' "$hash" "$(date -u +%G-W%V)"
}

# Builds the lab image (and kailos-dev if missing); $1 = force. Prints the tag.
build_image() {
    local dev lab hash
    dev="$(dev_image)"
    hash="$(cat "$root/tools/lab/Containerfile"; printf %s "$dev")"
    hash="$(printf %s "$hash" | sha256sum | cut -c1-12)"
    lab="localhost/kailos-lab:$hash"
    if [[ "${1:-}" != force ]] && podman image exists "$lab"; then
        printf '%s' "$lab"
        return 0
    fi
    if ! podman image exists "$dev"; then
        echo "run.sh: building $dev (first run takes a few minutes)" >&2
        podman build --quiet --file "$root/tools/dev/Containerfile" --tag "$dev" "$root" >/dev/null
    fi
    echo "run.sh: building $lab" >&2
    podman build --quiet --build-arg "DEV_IMAGE=$dev" \
        --file "$root/tools/lab/Containerfile" --tag "$lab" "$root" >/dev/null
    printf '%s' "$lab"
}

# True when the existing container mounts this checkout at /repo. A container
# keeps the mount it was created with: another worktree would test the wrong tree.
container_mounts_root() {
    local source
    source="$(podman inspect --format '{{range .Mounts}}{{if eq .Destination "/repo"}}{{.Source}}{{end}}{{end}}' "$container")"
    [[ "$source" == "$root" ]]
}

# Starts the container, or reuses it. The total memory is every VM plus a margin
# for QEMU and kailos-lab themselves.
ensure_container() {
    local image="$1" vms mem cpus
    if podman container exists "$container"; then
        if container_mounts_root; then
            podman start "$container" >/dev/null
            return 0
        fi
        echo "run.sh: the $container container was created for another checkout: recreating it (volumes kept)" >&2
        podman rm --force --time 0 "$container" >/dev/null
    fi
    vms="$(limit max_vms 3)"
    mem="$(limit memory_mb 4096)"
    cpus="$(limit cpus 4)"
    mkdir -p "$root/out/lab"
    podman run --detach --init --name "$container" \
        --device "${KAILOS_LAB_KVM_DEVICE:-/dev/kvm}" \
        --memory "$((vms * mem + 1024))m" --cpus "$cpus" \
        --volume "$data_volume:/data" \
        --volume "$root:/repo:ro" \
        --volume "$root/out/lab:/out" \
        --volume "$target_volume:$target_dir" \
        --volume "$cargo_volume:/opt/cargo/registry" \
        --volume "$cargo_git_volume:/opt/cargo/git" \
        --env KAILOS_LAB_DATA=/data --env KAILOS_LAB_OUT=/out \
        --workdir /repo \
        "$image" sleep infinity >/dev/null
}

# Runs a command in the container with kailos-lab on its PATH.
in_container() {
    local tty=()
    if [[ -t 0 && -t 1 ]]; then tty=(-t); fi
    podman exec --interactive "${tty[@]}" "$container" \
        bash -c 'PATH="$0/release:$PATH" exec "$@"' "$target_dir" "$@"
}

# Stops the container when `kailos-lab ls` reports no VM. Any doubt (ls fails,
# unexpected output) keeps it running: it must never stop while a VM exists.
stop_if_idle() {
    local listing
    listing="$(podman exec "$container" bash -c 'PATH="$0/release:$PATH" exec "$@"' \
        "$target_dir" kailos-lab --json ls 2>/dev/null)" || return 0
    if [[ "$listing" == *'"vms":[]'* ]]; then
        podman stop --time 0 "$container" >/dev/null
    fi
}

# The first argument that is not an option: the kailos-lab command.
lab_command() {
    local arg
    for arg in "$@"; do
        [[ "$arg" == --* ]] || { printf '%s' "$arg"; return 0; }
    done
}

main() {
    case "${1:-}" in
        --reset) reset; exit 0 ;;
        --build) build_image force >/dev/null; exit 0 ;;
    esac
    check_kvm
    local image status=0 cmd=(kailos-lab) check=""
    image="$(build_image)"
    ensure_container "$image"
    podman exec "$container" cargo build --locked --quiet --release -p kailos-lab >&2
    if [[ "${1:-}" == --run ]]; then
        shift
        [[ $# -gt 0 ]] || die "usage: run.sh --run <command> [args...]" 126
        cmd=()
        check=1
    else
        case "$(lab_command "$@")" in rm | run | smoke) check=1 ;; esac
    fi
    in_container "${cmd[@]}" "$@" || status=$?
    if [[ -n "$check" ]]; then stop_if_idle; fi
    exit "$status"
}

main "$@"
