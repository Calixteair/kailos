#!/usr/bin/env bats
# SPEC-0005 AC-1: `kailos-lab smoke` starts a clean VM, saves a screenshot,
# destroys the VM and exits 0.

setup() {
    load helper
}

# verifies: SPEC-0005/AC-1
@test "smoke exits 0, saves a PNG and leaves no VM" {
    run kailos-lab --json smoke
    [ "$status" -eq 0 ]
    [ "$(jq -r .ok <<<"$output")" = true ]
    shot="$(jq -r '.data.steps[] | select(.name == "screenshot") | .output' <<<"$output")"
    is_png "$(container_path "$shot")"
    [ "$(vm_count)" -eq 0 ]
}
