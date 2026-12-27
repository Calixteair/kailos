#!/usr/bin/env bats
# SPEC-0003 AC-7 and SPEC-0006 AC-5: the package tests run only in a disposable
# rootless container or a kailos-lab VM, never on the host. Runs in both lanes.

setup() {
    load helper
}

# verifies: SPEC-0003/AC-7
@test "a suite started without the container marker refuses to run" {
    printf '#!/usr/bin/env bats\nsetup() { load helper; }\n@test "x" { true; }\n' >"$BATS_TEST_TMPDIR/probe.bats"
    cp /packaging/tests/helper.bash "$BATS_TEST_TMPDIR/helper.bash"
    run env -u KAILOS_PKG_TEST bats "$BATS_TEST_TMPDIR/probe.bats"
    assert_failure
    assert_output --partial "refusing to run outside the package test container or VM"
}

# verifies: SPEC-0003/AC-7
# verifies: SPEC-0006/AC-5
@test "the guard needs the marker variable and a container file or a lab VM marker with a hypervisor" {
    run grep -F 'KAILOS_PKG_TEST:-}" != 1 ]] || ! in_test_environment' /packaging/tests/helper.bash
    assert_success
    run grep -F -e '-e /run/.containerenv' /packaging/tests/helper.bash
    assert_success
    run grep -F -e 'cat /etc/kailos-lab-vm 2>/dev/null)" == kailos-lab ]] && systemd-detect-virt --vm' /packaging/tests/helper.bash
    assert_success
}

# Run a probe suite against a copy of the guard where sed expression $1 is applied.
probe_guard() {
    printf '#!/usr/bin/env bats\nsetup() { load helper; }\n@test "x" { true; }\n' >"$BATS_TEST_TMPDIR/probe.bats"
    sed -e "$1" /packaging/tests/helper.bash >"$BATS_TEST_TMPDIR/helper.bash"
    run env KAILOS_PKG_TEST=1 bats "$BATS_TEST_TMPDIR/probe.bats"
}

# verifies: SPEC-0006/AC-5
@test "the marker variable alone is not enough: no container file and no lab VM file refuses" {
    probe_guard 's|/run/.containerenv|/nonexistent/containerenv|; s|/etc/kailos-lab-vm|/nonexistent/lab-vm|'
    assert_failure
    assert_output --partial "refusing to run outside the package test container or VM"
}

# verifies: SPEC-0006/AC-5
@test "the lab VM file without a hypervisor reported by systemd refuses" {
    echo kailos-lab >"$BATS_TEST_TMPDIR/marker"
    probe_guard "s|/run/.containerenv|/nonexistent/containerenv|; s|/etc/kailos-lab-vm|$BATS_TEST_TMPDIR/marker|; s|systemd-detect-virt --vm|false|"
    assert_failure
    assert_output --partial "refusing to run outside the package test container or VM"
}

# verifies: SPEC-0006/AC-5
@test "a lab VM file with other content refuses even with a hypervisor" {
    echo something-else >"$BATS_TEST_TMPDIR/marker"
    probe_guard "s|/run/.containerenv|/nonexistent/containerenv|; s|/etc/kailos-lab-vm|$BATS_TEST_TMPDIR/marker|; s|systemd-detect-virt --vm|true|"
    assert_failure
    assert_output --partial "refusing to run outside the package test container or VM"
}

# verifies: SPEC-0006/AC-5
@test "the lab VM file with the lab content and a hypervisor is accepted" {
    echo kailos-lab >"$BATS_TEST_TMPDIR/marker"
    probe_guard "s|/run/.containerenv|/nonexistent/containerenv|; s|/etc/kailos-lab-vm|$BATS_TEST_TMPDIR/marker|; s|systemd-detect-virt --vm|true|"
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
@test "test.sh runs everything in podman or the lab VM and refuses to run inside one" {
    run grep -c 'podman run --rm' /tools-pkg/test.sh
    assert_output 1
    run grep -E '^[^#]*\b(sudo|pacman|bats)\b' <(sed -n '/^main()/,$p' /tools-pkg/test.sh)
    assert_failure
    run grep -c 'KAILOS_PKG_CONTAINERENV:-/run/.containerenv' /tools-pkg/test.sh
    assert_output 1
    run grep -c 'KAILOS_DEV_CONTAINER' /tools-pkg/test.sh
    assert_success
}

# verifies: SPEC-0006/AC-5
@test "test.sh reaches the VM only through the lab wrapper" {
    run grep -c 'tools/lab/run.sh" run packages' /tools-pkg/test.sh
    assert_output 1
    run grep -E '^[^#]*\b(qemu|kailos-lab)\b' /tools-pkg/test.sh
    assert_failure
}

# verifies: SPEC-0003/AC-7
@test "build.sh refuses the host and never uses sudo" {
    run grep -F 'KAILOS_DEV_CONTAINER:-}" == 1 && -f /run/.containerenv' /tools-pkg/build.sh
    assert_success
    run grep -E '^[^#]*\bsudo\b' /tools-pkg/build.sh
    assert_failure
}
