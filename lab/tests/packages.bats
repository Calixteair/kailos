#!/usr/bin/env bats
# SPEC-0006 AC-5: the package tests run in a VM and count the same tests as in
# the container. This suite runs in the lab container, where the repository is
# mounted read-only at /repo; `tools/pkg/test.sh` itself needs the host (podman),
# so the scenario is run directly.

setup() {
    load helper
}

# verifies: SPEC-0006/AC-5
@test "the package tests run in a VM and count as many tests as the container lane" {
    [ -s /repo/out/repo/kailos.db ] || skip "run just packages first"
    expected="$(bats --count /repo/packaging/tests)"
    cd /repo
    run kailos-lab --json run packages
    [ "$status" -eq 0 ]
    [ "$(jq -r .data.report.tests <<<"$output")" = "$expected" ]
    [ "$(vm_count)" -eq 0 ]
}
