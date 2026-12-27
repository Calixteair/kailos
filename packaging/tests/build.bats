#!/usr/bin/env bats
# SPEC-0003 AC-1: `just packages` produced the packages and the repository.
# Runs only in the test container (see helper.bash).

setup() {
    load helper
}

# verifies: SPEC-0003/AC-1
@test "kailos, kailos-keyring and kailos-test-keyring are in the repository with their database" {
    run kailos_pkg
    assert_success
    run keyring_pkg
    assert_success
    run test_keyring_pkg
    assert_success
    [ -f "$REPO/kailos.db" ]
    [ -f "$REPO/kailos.files" ]
}

# verifies: SPEC-0003/AC-1
@test "the database lists exactly kailos, kailos-keyring and kailos-test-keyring" {
    run bsdtar -tf "$REPO/kailos.db"
    assert_success
    assert_output --partial "kailos-0."
    assert_output --partial "kailos-keyring-0."
    assert_output --partial "kailos-test-keyring-0."
    [ "$(grep -c '/$' <<<"$output")" -eq 3 ]
}

# verifies: SPEC-0003/AC-1
@test "packages were made by makepkg with the architectures of the plan" {
    local pkg
    pkg="$(kailos_pkg)"
    run bsdtar -xOf "$pkg" .BUILDINFO
    assert_success
    assert_output --partial "buildtool = makepkg"
    run bsdtar -xOf "$pkg" .PKGINFO
    assert_output --partial "arch = x86_64"
    run bsdtar -xOf "$(keyring_pkg)" .PKGINFO
    assert_output --partial "arch = any"
}

# verifies: SPEC-0003/AC-1
@test "makepkg runs as the unprivileged builder user, never as root" {
    # makepkg itself refuses uid 0; build.sh starts it through runuser as builder
    # (the only path to the packages above), so a package here proves non-root.
    run grep -c 'runuser -u builder' /tools-pkg/build.sh
    assert_output 1
    run grep -E 'sudo' /tools-pkg/build.sh
    assert_failure
}

# verifies: SPEC-0003/AC-1
@test "the packages carry a numeric version and release 1" {
    run bsdtar -xOf "$(kailos_pkg)" .PKGINFO
    assert_output --regexp 'pkgver = [0-9]+(\.[0-9]+)*-1'
}
