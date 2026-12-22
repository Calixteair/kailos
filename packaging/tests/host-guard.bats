#!/usr/bin/env bats
# SPEC-0003 AC-7: the package tests run only in a disposable rootless
# container, never on the host. Runs only in the test container.

setup() {
    load helper
}

# verifies: SPEC-0003/AC-7
@test "a suite started without the container marker refuses to run" {
    printf '#!/usr/bin/env bats\nsetup() { load helper; }\n@test "x" { true; }\n' >"$BATS_TEST_TMPDIR/probe.bats"
    cp /packaging/tests/helper.bash "$BATS_TEST_TMPDIR/helper.bash"
    run env -u KAILOS_PKG_TEST bats "$BATS_TEST_TMPDIR/probe.bats"
    assert_failure
    assert_output --partial "refusing to run outside the package test container"
}

# verifies: SPEC-0003/AC-7
@test "the guard checks both the marker variable and the container file" {
    run grep -F 'KAILOS_PKG_TEST:-}" != 1 || ! -e /run/.containerenv' /packaging/tests/helper.bash
    assert_success
}

# verifies: SPEC-0003/AC-7
@test "every suite loads the guarded helper" {
    local f
    for f in /packaging/tests/*.bats; do
        run grep -c 'load helper' "$f"
        assert_success
    done
}

# verifies: SPEC-0003/AC-7
@test "test.sh runs everything in a throwaway podman container and refuses to run inside one" {
    run grep -c 'podman run --rm' /tools-pkg/test.sh
    assert_output 1
    run grep -E '^[^#]*\b(sudo|pacman|bats)\b' <(sed -n '/^main()/,$p' /tools-pkg/test.sh)
    assert_failure
    run grep -c '/run/.containerenv' /tools-pkg/test.sh
    assert_output 1
}

# verifies: SPEC-0003/AC-7
@test "build.sh refuses the host and never uses sudo" {
    run grep -F 'KAILOS_DEV_CONTAINER:-}" == 1 && -f /run/.containerenv' /tools-pkg/build.sh
    assert_success
    run grep -E '^[^#]*\bsudo\b' /tools-pkg/build.sh
    assert_failure
}
