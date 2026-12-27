#!/usr/bin/env bats
# SPEC-0005 AC-12, AC-13 and AC-14: the tools/lab/run.sh wrapper, tested with a
# fake podman and a fake KVM device. No VM, no KVM and no real container.

setup() {
    load ../test_helper
    work="$BATS_TEST_TMPDIR"
    tree="$work/tree"
    bin="$work/bin"
    calls="$work/podman.log"
    mkdir -p "$tree/tools/lab" "$tree/tools/dev" "$tree/lab" "$bin"
    cp "$REPO_ROOT/tools/lab/run.sh" "$REPO_ROOT/tools/lab/Containerfile" "$tree/tools/lab/"
    cp "$REPO_ROOT/tools/dev/Containerfile" "$tree/tools/dev/"
    cp "$REPO_ROOT/rust-toolchain.toml" "$tree/"
    printf '[limits]\nmax_vms = 2\nmemory_mb = 1000\ncpus = 3\n' >"$tree/lab/lab.toml"
    make_fake_podman
    make_path
    : >"$work/kvm"
    export KAILOS_LAB_KVM_DEVICE="$work/kvm"
    export FAKE_PODMAN_LOG="$calls" FAKE_TREE="$tree"
}

# A podman that only logs its arguments, one call per line. `image exists`
# succeeds and `container exists` fails unless FAKE_CONTAINER_EXISTS=1. The
# `kailos-lab --json ls` exec prints FAKE_LS_OUTPUT (default: no VM) and any
# other exec exits with FAKE_EXEC_CODE (default 0).
make_fake_podman() {
    cat >"$bin/podman" <<'FAKE'
#!/bin/sh
printf '%s\n' "$*" >>"$FAKE_PODMAN_LOG"
case "$1 $2" in
    "image exists") exit 0 ;;
    "container exists") [ "${FAKE_CONTAINER_EXISTS:-0}" = 1 ]; exit ;;
    "inspect --format") printf '%s\n' "${FAKE_MOUNT_SOURCE:-$FAKE_TREE}"; exit 0 ;;
esac
case "$*" in
    *"kailos-lab --json ls"*) printf '%s\n' "${FAKE_LS_OUTPUT:-{\"ok\":true,\"data\":{\"vms\":[]}\}}" ;;
    "exec --interactive"*) exit "${FAKE_EXEC_CODE:-0}" ;;
esac
FAKE
    chmod +x "$bin/podman"
}

# The restricted PATH: the fake podman plus the few utilities the wrapper needs
# (awk, cat, cut, date, mkdir, sha256sum). Nothing else.
make_path() {
    local tool
    for tool in awk cat cut date mkdir sha256sum; do
        ln -s "$(command -v "$tool")" "$bin/$tool"
    done
}

# Run the wrapper with the restricted PATH only.
lab() {
    PATH="$bin" run "$BASH" "$tree/tools/lab/run.sh" "$@"
}

# The logged `podman run` line.
run_line() {
    grep '^run ' "$calls"
}

# verifies: SPEC-0005/AC-13
@test "missing KVM exits 125 with a hint and never calls podman" {
    rm "$work/kvm"
    lab list
    assert_failure 125
    assert_output --partial "kvm"
    assert_output --partial "virtualization"
    [[ ! -e "$calls" ]]
    [[ ! -e "$tree/out" ]]
}

# verifies: SPEC-0005/AC-13
@test "unreadable KVM says how to grant access and never calls podman" {
    chmod 000 "$work/kvm"
    if [[ -r "$work/kvm" ]]; then skip "running as root, permissions are not enforced"; fi
    lab list
    assert_failure 125
    assert_output --partial "kvm group"
    assert_output --partial "setfacl"
    [[ ! -e "$calls" ]]
}

# verifies: SPEC-0005/AC-14
@test "works with only podman, coreutils and awk on PATH" {
    local tool
    for tool in git qemu-system-x86_64 qemu-img ssh scp curl gpg gpgv xorriso cargo; do
        [[ ! -e "$bin/$tool" ]]
        PATH="$bin" run command -v "$tool"
        assert_failure
    done
    lab list --json
    assert_success
    run_line
}

# verifies: SPEC-0005/AC-14
@test "fails with a hint when podman is missing" {
    rm "$bin/podman"
    lab list
    assert_failure
    assert_output --partial "podman not found"
}

# verifies: SPEC-0005/AC-12
@test "podman run publishes no port" {
    lab list
    assert_success
    run run_line
    assert_success
    refute_output --regexp '(^| )(-p|-P|--publish|--publish-all)([ =]|$)'
}

# verifies: SPEC-0005/AC-12
@test "podman run mounts the repository read-only and passes KVM and limits" {
    lab list
    assert_success
    run run_line
    assert_output --partial "--volume $tree:/repo:ro"
    assert_output --partial "--volume $tree/out/lab:/out"
    assert_output --partial "--volume kailos-lab-data:/data"
    assert_output --partial "--device $work/kvm"
    assert_output --partial "--memory 3024m"
    assert_output --partial "--cpus 3"
    assert_output --partial "--env KAILOS_LAB_DATA=/data --env KAILOS_LAB_OUT=/out"
    assert_output --partial "--name kailos-lab"
}

# verifies: SPEC-0005/AC-12
@test "limits default to 3 VMs of 4096 MB and 4 cpus without lab.toml" {
    rm "$tree/lab/lab.toml"
    lab list
    assert_success
    run run_line
    assert_output --partial "--memory 13312m"
    assert_output --partial "--cpus 4"
}

# verifies: internal — limits validation of lab/lab.toml, no criterion covers it
@test "an invalid limit exits 125 before podman creates anything" {
    printf '[limits]\ncpus = many\n' >"$tree/lab/lab.toml"
    lab list
    assert_failure 125
    assert_output --partial "cpus"
    run grep -E '^(run|volume create) ' "$calls"
    assert_failure
}

# verifies: internal — wrapper reuses its container, no criterion covers it
@test "a running container is reused, not recreated" {
    FAKE_CONTAINER_EXISTS=1 lab list
    assert_success
    run run_line
    assert_failure
    run grep -F "exec" "$calls"
    assert_success
}

# verifies: SPEC-0006/AC-5
@test "a container created for another checkout is removed and recreated, volumes kept" {
    FAKE_CONTAINER_EXISTS=1 FAKE_MOUNT_SOURCE="$work/other-tree" lab list
    assert_success
    assert_output --partial "another checkout"
    run cat "$calls"
    assert_line "rm --force --time 0 kailos-lab"
    refute_output --partial "volume rm"
    run grep -c '^run ' "$calls"
    assert_output 1
}

# verifies: internal — wrapper plumbing: arguments reach kailos-lab
@test "kailos-lab runs through podman exec with its arguments" {
    lab vm create --json
    assert_success
    run grep '^exec ' "$calls"
    assert_output --partial "kailos-lab bash -c"
    assert_output --partial "vm create --json"
}

# verifies: internal — the wrapper's message carries no exit code
@test "a refusal prints its message without the exit code" {
    rm "$work/kvm"
    lab list
    assert_failure 125
    refute_output --regexp 'run\.sh: .*125$'
}

# verifies: internal — container stops with its last VM (plan, wrapper)
@test "the container stops after rm when no VM exists, keeping the exit code" {
    FAKE_CONTAINER_EXISTS=1 FAKE_EXEC_CODE=3 lab rm vm1
    assert_failure 3
    run grep -x "stop --time 0 kailos-lab" "$calls"
    assert_success
}

# verifies: internal — container never stops while a VM exists
@test "the container keeps running after rm while a VM exists" {
    FAKE_CONTAINER_EXISTS=1 FAKE_LS_OUTPUT='{"ok":true,"data":{"vms":[{"name":"a"}]}}' lab rm vm1
    assert_success
    run grep '^stop ' "$calls"
    assert_failure
}

# verifies: internal — container never stops on doubt
@test "the container keeps running when the VM listing fails" {
    FAKE_CONTAINER_EXISTS=1 FAKE_LS_OUTPUT='not json' lab smoke
    assert_success
    run grep '^stop ' "$calls"
    assert_failure
}

# verifies: internal — commands that remove no VM do not stop the container
@test "the container is not checked after ls" {
    FAKE_CONTAINER_EXISTS=1 lab ls
    assert_success
    run grep -E '^stop |--json ls' "$calls"
    assert_failure
}

# verifies: internal — --run stops the container only when no VM remains
@test "--run stops the container at the end when no VM exists" {
    FAKE_CONTAINER_EXISTS=1 lab --run bats /repo/lab/tests/
    assert_success
    run grep -x "stop --time 0 kailos-lab" "$calls"
    assert_success
}

# verifies: internal — reset cleanup, no criterion covers it
@test "--reset removes the container and every volume without needing KVM" {
    rm "$work/kvm"
    lab --reset
    assert_success
    run cat "$calls"
    assert_line "rm --force --time 0 kailos-lab"
    assert_line "volume rm --force kailos-lab-data kailos-lab-target kailos-lab-cargo kailos-lab-cargo-git"
    refute_output --partial "run "
}

# verifies: internal — image build order, no criterion covers it
@test "--build builds the dev image when missing, then the lab image" {
    cat >"$bin/podman" <<'FAKE'
#!/bin/sh
printf '%s\n' "$*" >>"$FAKE_PODMAN_LOG"
[ "$1 $2" != "image exists" ]
FAKE
    lab --build
    assert_success
    run grep -c '^build ' "$calls"
    assert_output 2
    run grep -F -- "--build-arg DEV_IMAGE=localhost/kailos-dev:" "$calls"
    assert_success
}
