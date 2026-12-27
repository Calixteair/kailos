#!/usr/bin/env bats
# SPEC-0005 AC-3, AC-4, AC-10 and AC-18 on one shared VM.
bats_require_minimum_version 1.5.0

setup_file() {
    load helper
    export VM="t-vm-$$"
    READY="$(ready_image)"
    export READY
    READY_SUM="$(sha256sum "$READY" | cut -d' ' -f1)"
    export READY_SUM
    kailos-lab new --name "$VM" >/dev/null
}

teardown_file() {
    load helper
    remove_vm "$VM"
}

setup() {
    load helper
}

# verifies: SPEC-0005/AC-3
@test "writes in a VM leave the ready image unchanged" {
    kailos-lab exec "$VM" -- sh -c 'dd if=/dev/urandom of=blob bs=1M count=20 && sync'
    [ -s "$DATA/vms/$VM/disk.qcow2" ]
    [ "$(sha256sum "$READY" | cut -d' ' -f1)" = "$READY_SUM" ]
}

# verifies: SPEC-0005/AC-4
@test "exec returns stdout, stderr and the exit code of the guest command" {
    code=0
    kailos-lab exec "$VM" -- sh -c 'echo out; echo err >&2; exit 7' \
        >"$BATS_TEST_TMPDIR/out" 2>"$BATS_TEST_TMPDIR/err" || code=$?
    [ "$code" -eq 7 ]
    [ "$(cat "$BATS_TEST_TMPDIR/out")" = out ]
    [ "$(cat "$BATS_TEST_TMPDIR/err")" = err ]
    run kailos-lab --json exec "$VM" -- sh -c 'echo out; echo err >&2; exit 7'
    [ "$status" -eq 7 ]
    [ "$(jq -r .source <<<"$output")" = guest ]
    [ "$(jq -r .exit_code <<<"$output")" = 7 ]
    [ "$(jq -r .data.stdout <<<"$output")" = out ]
    [ "$(jq -r .data.stderr <<<"$output")" = err ]
}

# verifies: SPEC-0005/AC-4
@test "exec passes arguments to the guest without shell interpretation" {
    # shellcheck disable=SC2016 # the literal $HOME must reach the guest unexpanded
    run kailos-lab exec "$VM" -- printf '%s|' 'a b' '$HOME' "it's"
    [ "$status" -eq 0 ]
    [ "$output" = "a b|\$HOME|it's|" ]
}

# verifies: SPEC-0005/AC-10
@test "rm leaves no process and no file" {
    other="t-rm-$$"
    kailos-lab new --name "$other" >/dev/null
    pid="$(cat "$DATA/vms/$other/qemu.pid")"
    kill -0 "$pid"
    kailos-lab rm "$other"
    run ! kill -0 "$pid"
    [ ! -e "$DATA/vms/$other" ]
    run ! pgrep -f "qemu.*-name $other"
}

# verifies: SPEC-0005/AC-10
@test "rm cleans up after QEMU was killed" {
    other="t-kill-$$"
    kailos-lab new --name "$other" >/dev/null
    pid="$(cat "$DATA/vms/$other/qemu.pid")"
    kill -9 "$pid"
    kailos-lab rm "$other"
    [ ! -e "$DATA/vms/$other" ]
    run ! pgrep -f "qemu.*-name $other"
    [ "$(kailos-lab --json ls | jq -r --arg n "$other" '[.data.vms[] | select(.name == $n)] | length')" -eq 0 ]
}

# verifies: SPEC-0005/AC-18
@test "every command prints exactly one JSON object" {
    commands=(
        "ls"
        "image ls"
        "exec $VM -- true"
        "shot $VM"
        "key $VM shift"
        "type $VM x"
        "push $VM lab/lab.toml /tmp/lab.toml"
        "logs $VM"
        "snap ls $VM"
        "stop $VM"
        "snap save $VM json-snap"
        "snap restore $VM json-snap"
        "start $VM"
        "rm ghost-$$"
    )
    for command in "${commands[@]}"; do
        # shellcheck disable=SC2086
        out="$(kailos-lab --json $command || true)"
        [ "$(printf '%s\n' "$out" | wc -l)" -eq 1 ] || { echo "$command: $out"; false; }
        jq -e 'type == "object" and has("command") and has("ok") and has("exit_code")' <<<"$out" >/dev/null \
            || { echo "$command: $out"; false; }
    done
}
