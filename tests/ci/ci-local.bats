#!/usr/bin/env bats
# SPEC-0001 AC-4: `just ci-local` runs the checks in order and stops at
# the first failure. cargo, bats, shellcheck and gitleaks are stubs (logged in
# $STUB_LOG) so the real suites are not rerun recursively; the link check is real.

setup() {
    load ../test_helper
    repo="$BATS_TEST_TMPDIR/repo"
    new_repo "$repo"
    copy_from_repo "$repo" justfile tools
    printf '#!/usr/bin/env bash\n' >"$repo/a.sh"
    printf '# Doc\n' >"$repo/README.md"
    commit_all "$repo" "baseline"
    stubs="$BATS_TEST_TMPDIR/stubs"
    mkdir -p "$stubs"
    local tool
    for tool in cargo bats shellcheck gitleaks; do
        ln -s "$REPO_ROOT/tests/fixtures/stub-tool" "$stubs/$tool"
    done
    export STUB_LOG="$BATS_TEST_TMPDIR/stub.log"
    : >"$STUB_LOG"
    export PATH="$stubs:$PATH"
    export KAILOS_DEV_CONTAINER=1
    unset STUB_FAIL
}

ci_local() {
    cd "$repo" || return 1
    run just ci-local
}


# verifies: SPEC-0001/AC-4, SPEC-0002/AC-14
@test "clean run executes the eight checks in order and prints OK" {
    ci_local
    assert_success
    assert_output --partial "ci-local: OK"
    assert_output --regexp "==> fmt-check.*==> clippy.*==> test.*==> spec-check.*==> shellcheck.*==> deny.*==> secrets.*==> links"
    run cat "$STUB_LOG"
    assert_line --index 0 --partial "cargo fmt --all --check"
    assert_line --index 1 --partial "cargo clippy --workspace --all-targets -- -D warnings"
    assert_line --index 2 "cargo test --workspace"
    assert_line --index 3 --partial "bats -r tests/"
    assert_line --index 4 "cargo run -q -p kailos-spec -- check"
    assert_line --index 5 "cargo run -q -p kailos-spec -- matrix --check"
    assert_line --index 6 --partial "shellcheck"
    assert_line --index 7 "cargo deny check"
    assert_line --index 8 --partial "gitleaks git"
}

# verifies: SPEC-0001/AC-4, SPEC-0002/AC-14
@test "failure of each stubbed check is named, exits non-zero and stops the run" {
    local case_ stubfail name later
    # "<stub line prefix>|<check name>|<first check that must not run>"
    for case_ in \
        "cargo fmt|fmt-check|clippy" \
        "cargo clippy|clippy|test" \
        "cargo test|test|spec-check" \
        "bats|test|spec-check" \
        "cargo run -q -p kailos-spec -- check|spec-check|shellcheck" \
        "cargo run -q -p kailos-spec -- matrix|spec-check|shellcheck" \
        "shellcheck|shellcheck|deny" \
        "cargo deny|deny|secrets" \
        "gitleaks|secrets|links"; do
        IFS='|' read -r stubfail name later <<<"$case_"
        : >"$STUB_LOG"
        export STUB_FAIL="$stubfail"
        ci_local
        [[ "$status" -ne 0 ]] || fail "$stubfail: expected non-zero exit"
        [[ "$output" == *"ci-local: FAILED: $name"* ]] || fail "$stubfail: not named $name: $output"
        [[ "$output" != *"ci-local: OK"* ]] || fail "$stubfail: printed OK"
        [[ "$output" != *"==> $later"* ]] || fail "$stubfail: ran $later after failure"
    done
}

# verifies: SPEC-0001/AC-4
@test "failing bats does not run later stub checks" {
    export STUB_FAIL="bats"
    ci_local
    assert_failure
    assert_output --partial "ci-local: FAILED: test"
    run grep -c -E '^(gitleaks|shellcheck)' "$STUB_LOG"
    assert_output "0"
}

# verifies: SPEC-0001/AC-4
@test "broken link fails the link check, named, as the last check" {
    printf '[x](missing.md)\n' >"$repo/doc.md"
    git -C "$repo" add -A
    ci_local
    assert_failure
    assert_output --partial "doc.md:1: broken link: missing.md"
    assert_output --partial "ci-local: FAILED: links"
    assert_output --partial "==> secrets"
}
