#!/usr/bin/env bats
# SPEC-0005 AC-7: a restored snapshot no longer contains later changes.

bats_require_minimum_version 1.5.0

setup_file() {
    load helper
    export VM="t-snap-$$"
    kailos-lab new --name "$VM" >/dev/null
}

teardown_file() {
    load helper
    remove_vm "$VM"
}

setup() {
    load helper
}

# verifies: SPEC-0005/AC-7
@test "a file written after the snapshot is gone after the restore" {
    kailos-lab exec "$VM" -- sh -c 'touch before && sync'
    kailos-lab stop "$VM"
    kailos-lab snap save "$VM" base
    kailos-lab start "$VM"
    kailos-lab exec "$VM" -- sh -c 'touch after && sync'
    kailos-lab exec "$VM" -- test -f after
    kailos-lab stop "$VM"
    kailos-lab snap restore "$VM" base
    kailos-lab start "$VM"
    kailos-lab exec "$VM" -- test -f before
    run kailos-lab exec "$VM" -- test -f after
    [ "$status" -eq 1 ]
}

# verifies: SPEC-0005/AC-7
@test "snapshots are listed and an unknown one is refused" {
    [ "$(kailos-lab --json snap ls "$VM" | jq -r '.data.snapshots | join(",")')" = base ]
    kailos-lab stop "$VM"
    run -127 kailos-lab snap restore "$VM" nope
}

# verifies: SPEC-0005/AC-7
@test "a snapshot saved after a restore still holds what the restored one held" {
    kailos-lab stop "$VM"
    kailos-lab start "$VM"
    kailos-lab exec "$VM" -- sh -c 'touch one && sync'
    kailos-lab stop "$VM"
    kailos-lab snap save "$VM" s1
    kailos-lab start "$VM"
    kailos-lab exec "$VM" -- sh -c 'touch junk && sync'
    kailos-lab stop "$VM"
    kailos-lab snap restore "$VM" s1
    kailos-lab start "$VM"
    kailos-lab exec "$VM" -- sh -c 'touch two && sync'
    kailos-lab stop "$VM"
    kailos-lab snap save "$VM" s2
    kailos-lab snap restore "$VM" s1
    kailos-lab snap restore "$VM" s2
    kailos-lab start "$VM"
    kailos-lab exec "$VM" -- test -f before
    kailos-lab exec "$VM" -- test -f one
    kailos-lab exec "$VM" -- test -f two
    run kailos-lab exec "$VM" -- test -f junk
    [ "$status" -eq 1 ]
    # Every snapshot and the disk are backed by the ready image alone.
    kailos-lab stop "$VM"
    run qemu-img info --backing-chain "$DATA/vms/$VM/snaps/s2.qcow2"
    [ "$(grep -c '^image:' <<<"$output")" -eq 2 ]
}
