#!/usr/bin/env bats
# SPEC-0002 AC-13: tools/fetch-pr-data.sh with a fake gh.

setup() {
    load ../test_helper
    command -v jq >/dev/null 2>&1 || skip "needs jq (provided by the kailos-dev image)"
    bin="$BATS_TEST_TMPDIR/bin"
    out="$BATS_TEST_TMPDIR/out"
    mkdir -p "$bin"
    # Fake gh: canned lines per endpoint; the endpoint matching FAIL_ON prints
    # its lines, then fails like a network error in the middle of a listing.
    cat >"$bin/gh" <<'FAKE'
#!/usr/bin/env bash
[[ "$1" == api ]] || exit 0
args="$*"
case "$args" in
    *pulls\?state=closed*)
        echo '{"number":3,"body":"Spec: SPEC-0001","merged_at":"2026-01-02T00:00:00Z"}' ;;
    */commits\?*) echo '{"sha":"abc","date":"2026-01-01T00:00:00Z"}' ;;
    */reviews\?*) echo '{"state":"CHANGES_REQUESTED"}' ;;
    */actions/runs\?*) printf '11\n12\n' ;;
esac
[[ -z "${FAIL_ON:-}" || "$args" != *"$FAIL_ON"* ]]
FAKE
    chmod +x "$bin/gh"
    PATH="$bin:$PATH"
}

# verifies: SPEC-0002/AC-13
@test "writes the contract fields for each merged pull request" {
    run "$REPO_ROOT/tools/fetch-pr-data.sh" "$out"
    assert_success
    run jq -c . "$out/pulls.json"
    assert_output '[{"number":3,"body":"Spec: SPEC-0001","merged_at":"2026-01-02T00:00:00Z","commits":[{"sha":"abc","date":"2026-01-01T00:00:00Z"}],"reviews":[{"state":"CHANGES_REQUESTED"}],"failed_runs":2}]'
}

# verifies: SPEC-0002/AC-13
@test "a gh failure on any endpoint fails and writes no partial data" {
    local endpoint
    for endpoint in 'state=closed' '/commits?' '/reviews?' '/actions/runs?'; do
        rm -rf "$out"
        FAIL_ON="$endpoint" run "$REPO_ROOT/tools/fetch-pr-data.sh" "$out"
        assert_failure
        [[ ! -e "$out/pulls.json" ]] || fail "partial data written when $endpoint fails"
    done
}
