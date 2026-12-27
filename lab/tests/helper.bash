# shellcheck shell=bash disable=SC2034
# Shared by the KVM suites of lab/tests. They run inside the lab container
# (`just lab-test`), where `kailos-lab` is on PATH; never call them on the host.

DATA="${KAILOS_LAB_DATA:-/data}"

# Container path of a host path printed by the lab (host out/lab/x is /out/x).
container_path() {
    printf '/out/%s' "${1#out/lab/}"
}

# True when $1 is a PNG file.
is_png() {
    [ -s "$1" ] && [ "$(head -c 8 "$1" | od -An -tx1 | tr -d ' \n')" = 89504e470d0a1a0a ]
}

# Path of the newest ready image (newest date, then newest provisioning version).
ready_image() {
    kailos-lab --json image ls \
        | jq -r '[.data.images[] | select(.kind == "ready")] | sort_by([.date, (.version // 0)]) | last | .path'
}

# Number of VMs the lab knows.
vm_count() {
    kailos-lab --json ls | jq '.data.vms | length'
}

# Remove a VM and ignore the case where it does not exist.
remove_vm() {
    kailos-lab rm "$1" >/dev/null 2>&1 || true
}

# Run a guest command until it succeeds, for at most $1 seconds.
retry() {
    local seconds="$1" i
    shift
    for ((i = 0; i < seconds; i++)); do
        if "$@" >/dev/null 2>&1; then return 0; fi
        sleep 1
    done
    return 1
}
