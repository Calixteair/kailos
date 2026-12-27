#!/usr/bin/env bats
# SPEC-0006 AC-5 and AC-6: the lane choice of tools/pkg/test.sh, tested with a
# fake podman, a fake lab wrapper, a fake package build and a fake KVM device.
# No VM, no KVM and no real container.

setup() {
    load ../test_helper
    work="$BATS_TEST_TMPDIR"
    tree="$work/tree"
    calls="$work/calls.log"
    mkdir -p "$tree/tools/pkg" "$tree/tools/dev" "$tree/tools/lab" \
        "$tree/packaging" "$tree/installer" "$work/bin"
    cp "$REPO_ROOT/tools/pkg/test.sh" "$tree/tools/pkg/"
    : >"$tree/packaging/file"
    make_fakes
    init_git
    PATH="$work/bin:$PATH"
    # A character device every user can read and write stands for /dev/kvm.
    export KAILOS_LAB_KVM_DEVICE=/dev/null
    export KAILOS_PKG_CONTAINERENV="$work/no-containerenv"
    unset KAILOS_DEV_CONTAINER
    export FAKE_LOG="$calls" FAKE_ROOT="$tree"
    : >"$calls"
}

# Fakes that log "<name> <args>" per call: podman, the lab wrapper (prints
# FAKE_LAB_OUTPUT, exits FAKE_LAB_CODE) and the dev wrapper (a build creates
# out/repo/kailos.db).
make_fakes() {
    # shellcheck disable=SC2016 # the fake expands its own variables
    printf '#!/bin/sh\necho "podman $*" >>"$FAKE_LOG"\n' >"$work/bin/podman"
    cat >"$tree/tools/lab/run.sh" <<'FAKE'
#!/bin/sh
echo "lab $*" >>"$FAKE_LOG"
printf '%s\n' "${FAKE_LAB_OUTPUT:-ok: true
tests: 65}"
exit "${FAKE_LAB_CODE:-0}"
FAKE
    cat >"$tree/tools/dev/run.sh" <<'FAKE'
#!/bin/sh
echo "dev $*" >>"$FAKE_LOG"
mkdir -p out/repo
: >out/repo/kailos.db
git rev-parse HEAD >out/repo/.source-commit
FAKE
    chmod +x "$work/bin/podman" "$tree/tools/lab/run.sh" "$tree/tools/dev/run.sh"
}

# The tree is a git repository with everything committed, as test.sh asks git
# for HEAD and for uncommitted changes.
init_git() {
    git -C "$tree" init --quiet
    git -C "$tree" add -A
    git -C "$tree" -c user.name=test -c user.email=test@example.invalid \
        commit --quiet --message initial
}

# A current out/repo: the database is newer than everything under packaging/
# and the marker names the current commit.
fresh_repo() {
    mkdir -p "$tree/out/repo"
    touch -d '1 hour ago' "$tree/packaging/file"
    : >"$tree/out/repo/kailos.db"
    git -C "$tree" rev-parse HEAD >"$tree/out/repo/.source-commit"
}

# Commit a change to the file $1 (relative to the tree).
commit_change() {
    mkdir -p "$tree/${1%/*}"
    echo change >>"$tree/$1"
    git -C "$tree" add -A
    git -C "$tree" -c user.name=test -c user.email=test@example.invalid \
        commit --quiet --message change
}

pkg_test() {
    run "$BASH" "$tree/tools/pkg/test.sh" "$@"
}

# verifies: SPEC-0006/AC-6
@test "without usable KVM the container lane runs after the exact message" {
    fresh_repo
    export KAILOS_LAB_KVM_DEVICE="$work/missing"
    pkg_test
    assert_success
    assert_line --index 0 "package-test: KVM not usable, running in a container"
    run grep -c '^podman run --rm' "$calls"
    assert_output 1
    run grep -c '^lab ' "$calls"
    assert_output 0
}

# verifies: SPEC-0006/AC-6
@test "a KVM path that is not a readable and writable character device counts as unusable" {
    fresh_repo
    : >"$work/regular-file"
    export KAILOS_LAB_KVM_DEVICE="$work/regular-file"
    pkg_test
    assert_success
    assert_line --index 0 "package-test: KVM not usable, running in a container"
    run grep -c '^podman run' "$calls"
    assert_output 1
}

# verifies: SPEC-0006/AC-5
@test "with KVM the VM lane runs the packages scenario and prints the test count" {
    fresh_repo
    pkg_test
    assert_success
    assert_line "package-test: 65 tests passed in a VM"
    refute_output --partial "KVM not usable"
    run cat "$calls"
    assert_output "lab run packages"
}

# verifies: SPEC-0006/AC-5
@test "the exit code of the wrapper is propagated and no success line is printed" {
    fresh_repo
    FAKE_LAB_CODE=3 FAKE_LAB_OUTPUT=$'ok: false\ntests: 12' pkg_test
    assert_failure 3
    refute_output --partial "tests passed in a VM"
}

# verifies: SPEC-0006/AC-5
@test "--lane container forces the container even with KVM" {
    fresh_repo
    pkg_test --lane container
    assert_success
    refute_output --partial "KVM not usable"
    run grep -c '^lab ' "$calls"
    assert_output 0
    run grep -c '^podman run' "$calls"
    assert_output 1
}

# verifies: SPEC-0006/AC-5
@test "--lane vm forces the VM lane even without KVM" {
    fresh_repo
    export KAILOS_LAB_KVM_DEVICE="$work/missing"
    pkg_test --lane vm
    assert_success
    assert_line "package-test: 65 tests passed in a VM"
}

# verifies: SPEC-0006/AC-5
@test "a missing out/repo triggers the package build, in both lanes" {
    pkg_test
    assert_success
    run head -n 1 "$calls"
    assert_output "dev tools/pkg/build.sh"
    rm -rf "$tree/out"
    : >"$calls"
    pkg_test --lane container
    assert_success
    run head -n 1 "$calls"
    assert_output "dev tools/pkg/build.sh"
}

# verifies: SPEC-0006/AC-5
@test "an out/repo older than packaging triggers the build, a current one does not" {
    fresh_repo
    touch "$tree/packaging/file"
    touch -d '1 hour ago' "$tree/out/repo/kailos.db"
    pkg_test
    run head -n 1 "$calls"
    assert_output "dev tools/pkg/build.sh"
    fresh_repo
    : >"$calls"
    pkg_test
    run grep -c '^dev ' "$calls"
    assert_output 0
}

# verifies: SPEC-0006/AC-5
@test "an out/repo built from another commit than HEAD triggers the build" {
    fresh_repo
    commit_change crates/lib.rs
    pkg_test --lane container
    assert_success
    run head -n 1 "$calls"
    assert_output "dev tools/pkg/build.sh"
}

# verifies: SPEC-0006/AC-5
@test "an out/repo without the source marker triggers the build" {
    fresh_repo
    rm "$tree/out/repo/.source-commit"
    pkg_test --lane container
    run head -n 1 "$calls"
    assert_output "dev tools/pkg/build.sh"
}

# verifies: SPEC-0006/AC-5
@test "uncommitted changes under the packaged directories are reported, others are not" {
    fresh_repo
    echo change >>"$tree/packaging/file"
    touch -d '1 hour ago' "$tree/packaging/file"
    pkg_test --lane container
    assert_line "package-test: uncommitted changes are not packaged (build.sh packages HEAD)"
    git -C "$tree" checkout --quiet -- packaging/file
    echo note >"$tree/notes.txt"
    pkg_test --lane container
    refute_output --partial "uncommitted changes"
}

# verifies: SPEC-0006/AC-5
@test "a VM run that succeeds without a test count fails with a message" {
    fresh_repo
    FAKE_LAB_OUTPUT='ok: true' pkg_test
    assert_failure
    assert_output --partial "no 'tests: <n>' line"
    refute_output --partial "tests passed in a VM"
}

# verifies: SPEC-0006/AC-5
@test "--lane vm with --repo-setup is a usage error and starts nothing" {
    fresh_repo
    pkg_test --lane vm --repo-setup
    assert_failure
    assert_output --partial "container lane only"
    run cat "$calls"
    assert_output ""
}

# verifies: SPEC-0006/AC-5
@test "--repo-setup alone uses the container lane" {
    fresh_repo
    pkg_test --repo-setup
    assert_success
    run grep -c '^podman run' "$calls"
    assert_output 1
}

# verifies: SPEC-0003/AC-7
@test "test.sh refuses to run inside a container" {
    fresh_repo
    : >"$work/no-containerenv"
    pkg_test
    assert_failure
    assert_output --partial "run it on the host"
    run cat "$calls"
    assert_output ""
}

# verifies: SPEC-0003/AC-7
@test "inside a container the refusal comes before the KVM message" {
    fresh_repo
    : >"$work/no-containerenv"
    export KAILOS_LAB_KVM_DEVICE="$work/missing"
    pkg_test
    assert_failure
    refute_output --partial "KVM not usable"
}
