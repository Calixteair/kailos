#!/usr/bin/env bats
# SPEC-0001 AC-8: `just secrets` scans the whole history. The fake secret is
# built at runtime so that no secret-looking literal exists in this repository.

setup() {
    load ../test_helper
    require_container
    repo="$BATS_TEST_TMPDIR/repo"
    new_repo "$repo"
    copy_from_repo "$repo" justfile tools .gitleaks.toml
    export KAILOS_DEV_CONTAINER=1
    # GitHub personal access token shape, assembled from parts.
    fake="gh""p_""aB3dE6gH9jK2mN5pQ8sT1vW4yZ7bC0eF3hJ6"
}

# verifies: SPEC-0001/AC-8
@test "secret removed in a later commit is still found, naming commit and file" {
    commit_all "$repo" "baseline"
    printf 'token = "%s"\n' "$fake" >"$repo/leaked-config.txt"
    commit_all "$repo" "add config"
    local bad
    bad="$(git -C "$repo" rev-parse HEAD)"
    git -C "$repo" rm --quiet leaked-config.txt
    commit_all "$repo" "remove config"
    cd "$repo"
    run just secrets
    assert_failure
    assert_output --partial "$bad"
    assert_output --partial "leaked-config.txt"
    refute_output --partial "$fake"
}

# verifies: SPEC-0001/AC-8
@test "history without a secret passes" {
    printf 'nothing here\n' >"$repo/ok.txt"
    commit_all "$repo" "clean"
    cd "$repo"
    run just secrets
    assert_success
}
