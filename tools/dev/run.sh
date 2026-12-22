#!/usr/bin/env bash
# Run a command inside the kailos-dev image (rootless podman), or directly when
# already inside it. `run.sh --build` only builds the image, `--prune` removes
# the older kailos-dev images.
set -euo pipefail

die() { echo "run.sh: $*" >&2; exit 1; }

if [[ "${KAILOS_DEV_CONTAINER:-}" == 1 && "${1:-}" != --build && "${1:-}" != --prune ]]; then
    exec "$@"
fi

command -v podman >/dev/null 2>&1 \
    || die "podman not found; install it (for example 'sudo apt install podman' or 'sudo pacman -S podman')"

root="$(git rev-parse --show-toplevel)"
containerfile="$root/tools/dev/Containerfile"
toolchain="$root/rust-toolchain.toml"
[[ -f "$containerfile" && -f "$toolchain" ]] \
    || die "tools/dev/Containerfile and rust-toolchain.toml must exist in $root"

# The tag carries the ISO week so the rolling Arch base is rebuilt weekly, like
# in CI. Old tags pile up: remove them with `just image-prune`.
hash="$(cat "$containerfile" "$toolchain" | sha256sum | cut -c1-12)"
image="localhost/kailos-dev:$hash-$(date -u +%G-W%V)"
# One target volume per checkout: a shared one would mix mtimes of unrelated
# trees mounted at the same /work and report stale builds as fresh.
tag="$(printf %s "$root" | sha256sum | cut -c1-12)"

build_image() {
    podman image exists "$image" && return 0
    echo "run.sh: building $image (first run takes a few minutes)" >&2
    podman build --quiet --file "$containerfile" --tag "$image" "$root" >/dev/null
}

# In a git worktree /work/.git is a file pointing at the common git dir, which
# lives outside the mount: mount it at the same absolute path.
git_mount() {
    local common
    common="$(git -C "$root" rev-parse --path-format=absolute --git-common-dir)"
    if [[ "$common" != "$root/.git" ]]; then
        printf '%s\n' --volume "$common:$common"
    fi
}

if [[ "${1:-}" == --prune ]]; then
    podman images --format '{{.Repository}}:{{.Tag}}' localhost/kailos-dev |
        { grep -vxF "$image" || true; } | xargs -r podman rmi
    exit 0
fi

build_image
if [[ "${1:-}" == --build ]]; then
    exit 0
fi
[[ $# -gt 0 ]] || die "usage: run.sh [--build | <command> [args...]]"

tty=()
if [[ -t 0 ]]; then tty=(-t); fi
mapfile -t extra < <(git_mount)

# Rootless default mapping: container root is the host user, so files written
# to the mounted repository stay owned by the host user.
exec podman run --rm --init "${tty[@]}" "${extra[@]}" \
    --volume "$root:/work" \
    --volume kailos-dev-cargo:/opt/cargo/registry \
    --volume kailos-dev-cargo-git:/opt/cargo/git \
    --volume "kailos-dev-advisory:/opt/cargo/advisory-dbs" \
    --volume "kailos-dev-target-$tag:/cache/target" \
    --workdir /work \
    "$image" "$@"
