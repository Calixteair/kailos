#!/usr/bin/env bats
# SPEC-0005 AC-8 and AC-9: a scenario stops at its first failed step, names it,
# and a failed or timed-out step leaves a serial log and a last screenshot.

setup() {
    load helper
}

# Write a scenario of three steps to $BATS_TEST_TMPDIR/s.toml: boot, a failing
# step `$1` with the extra TOML lines `$2`, and a step that must never run.
write_scenario() {
    cat >"$BATS_TEST_TMPDIR/s.toml" <<TOML
[vm]
memory = 1024
cpus = 1

[[step]]
name = "boot"
wait = ["true"]
timeout = 240

[[step]]
name = "$1"
$2

[[step]]
name = "never"
exec = ["touch", "/tmp/never-ran"]
TOML
}

# Check the evidence of a failed run in the JSON $1: both files exist and the
# paths were printed.
assert_evidence() {
    local serial shot
    serial="$(jq -r .data.serial_log <<<"$1")"
    shot="$(jq -r .data.screenshot <<<"$1")"
    [[ "$serial" == out/lab/*/serial.log ]]
    [[ "$shot" == out/lab/*/shot-last.png ]]
    [ -s "$(container_path "$serial")" ]
    is_png "$(container_path "$shot")"
}

# verifies: SPEC-0005/AC-8
# verifies: SPEC-0005/AC-9
@test "a failing step stops the run, is named, and leaves evidence; --keep keeps the VM" {
    write_scenario broken 'exec = ["sh", "-c", "echo bad >&2; exit 3"]'
    run kailos-lab --json run --keep "$BATS_TEST_TMPDIR/s.toml"
    [ "$status" -eq 1 ]
    vm="$(jq -r .data.vm <<<"$output")"
    [[ "$(jq -r .error <<<"$output")" == *"step \`broken\` failed"* ]]
    [ "$(jq -r .data.step <<<"$output")" = broken ]
    assert_evidence "$output"
    kailos-lab exec "$vm" -- test ! -e /tmp/never-ran
    kailos-lab rm "$vm"
}

# verifies: SPEC-0005/AC-9
@test "a timed-out step leaves evidence and the VM is removed" {
    write_scenario slow 'exec = ["sleep", "60"]
timeout = 3'
    run kailos-lab --json run "$BATS_TEST_TMPDIR/s.toml"
    [ "$status" -eq 1 ]
    [[ "$(jq -r .error <<<"$output")" == *"step \`slow\` failed"*"timed out"* ]]
    assert_evidence "$output"
    [ "$(vm_count)" -eq 0 ]
}

# verifies: SPEC-0005/AC-8
@test "a scenario that succeeds exits 0 and removes its VM" {
    cat >"$BATS_TEST_TMPDIR/ok.toml" <<'TOML'
[vm]
memory = 1024
cpus = 1

[[step]]
name = "boot"
wait = ["true"]
timeout = 240

[[step]]
name = "expected failure"
exec = ["sh", "-c", "exit 4"]
expect_code = 4
TOML
    run kailos-lab --json run "$BATS_TEST_TMPDIR/ok.toml"
    [ "$status" -eq 0 ]
    [ "$(vm_count)" -eq 0 ]
}
