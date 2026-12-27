#!/usr/bin/env bats
# SPEC-0006 AC-1 to AC-3: Hyprland starts in a VM, on the virtual display or,
# without a display device, on a headless output; a screenshot proves it and
# the result names the output.

setup() {
    load helper
}

# Width and height of the PNG $1, read from its IHDR chunk.
png_size() {
    local hex
    hex="$(head -c 24 "$1" | tail -c 8 | od -An -tx1 | tr -d ' \n')"
    printf '%dx%d' "0x${hex:0:8}" "0x${hex:8:8}"
}

# verifies: SPEC-0006/AC-1
# verifies: SPEC-0006/AC-3
@test "hyprland starts on the virtual display, 1920x1080, and the result says so" {
    run kailos-lab --json run hyprland
    [ "$status" -eq 0 ]
    [ "$(jq -r .ok <<<"$output")" = true ]
    [ "$(jq -r '[.data.steps[] | select(.name == "hyprland answers")] | length' <<<"$output")" -eq 1 ]
    shot="$(jq -r '.data.steps[] | select(.name == "screenshot") | .output' <<<"$output")"
    is_png "$(container_path "$shot")"
    [ "$(png_size "$(container_path "$shot")")" = 1920x1080 ]
    [ "$(jq -r .data.report.output <<<"$output")" = virtual-display ]
    [ "$(vm_count)" -eq 0 ]
}

# verifies: SPEC-0006/AC-2
# verifies: SPEC-0006/AC-3
@test "without a display device the scenario still succeeds and takes a screenshot in the guest" {
    run kailos-lab --json run --no-display hyprland
    [ "$status" -eq 0 ]
    [ "$(jq -r .ok <<<"$output")" = true ]
    [ "$(jq -r .data.report.output <<<"$output")" = headless ]
    [ "$(jq -r '.data.steps[] | select(.name == "hyprland answers") | .recovered' <<<"$output")" = true ]
    pulled="$(jq -r '.data.steps[] | select(.name == "fetch the grim screenshot") | .output' <<<"$output")"
    is_png "$(container_path "$pulled")"
    [ "$(vm_count)" -eq 0 ]
}
