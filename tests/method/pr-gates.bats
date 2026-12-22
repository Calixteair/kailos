#!/usr/bin/env bats
# SPEC-0002 AC-15, AC-16: the pull request gates workflow runs the checks with
# the pull request data and keeps the token away from the code under test.

setup() {
    load ../test_helper
    wf="$REPO_ROOT/.github/workflows/pr-gates.yml"
}

# Workflow without comments.
code() {
    sed 's/[[:space:]]*#.*$//' "$wf"
}

# verifies: SPEC-0002/AC-15, SPEC-0002/AC-16
@test "pr-gates triggers on pull_request with the six event types" {
    local t
    run code
    assert_line --regexp '^  pull_request:$'
    for t in opened synchronize reopened edited labeled unlabeled; do
        assert_line --regexp "^    types: \\[.*\\b$t\\b.*\\]\$"
    done
}

# verifies: SPEC-0002/AC-15, SPEC-0002/AC-16
@test "pr-gates runs check with --base, --pr and --strict" {
    run bash -c "sed 's/[[:space:]]*#.*\$//' '$wf' | grep -E 'kailos-spec -- check '"
    assert_success
    assert_output --partial '--base HEAD^1 '
    assert_output --partial '--pr '
    assert_output --partial '--strict'
}

# verifies: SPEC-0002/AC-16
@test "the token is only in the env of the step that calls gh api" {
    local out
    out="$(code | awk '
        /^      - /{ if (step != "") report(); step=$0; token=0; gh=0; next }
        /github\.token|GH_TOKEN/{ token=1 }
        /gh api/{ gh=1 }
        function report() { if (token != gh) print "MISMATCH: " step }
        END { report() }')"
    [[ -z "$out" ]] || fail "$out"
    run code
    assert_output --regexp 'GH_TOKEN: \$\{\{ github\.token \}\}'
    [[ "$(code | grep -c 'github\.token')" -eq 1 ]]
    [[ "$(code | grep -c 'GH_TOKEN')" -eq 1 ]]
}

# verifies: SPEC-0002/AC-16
@test "the token step comes right after the checkout, before any code of the pull request" {
    run bash -c "sed 's/[[:space:]]*#.*\$//' '$wf' | grep -E '^      - '"
    assert_success
    assert_line --index 0 --partial 'uses: actions/checkout@'
    assert_line --index 1 --partial 'name: Write event.json'
}

# verifies: SPEC-0002/AC-16
@test "no expression is interpolated inside a run block" {
    local out
    out="$(code | awk '
        /^[[:space:]]+run:[[:space:]]*[|>][-+]?[[:space:]]*$/ { match($0, /^ */); ind=RLENGTH; inrun=1; next }
        inrun && NF && match($0, /^ */) && RLENGTH <= ind { inrun=0 }
        /^[[:space:]]+run:/ && !inrun { if (index($0, "${{")) print NR ": " $0; next }
        inrun && index($0, "${{") { print NR ": " $0 }')"
    [[ -z "$out" ]] || fail "expression in run: $out"
}

# verifies: SPEC-0002/AC-16
@test "permissions are read-only and limited to contents, pull-requests, issues" {
    local block
    block="$(code | awk '/^permissions:/{p=1;print;next} p&&/^[^[:space:]]/{p=0} p&&NF{print}')"
    [[ "$block" == $'permissions:\n  contents: read\n  pull-requests: read\n  issues: read' ]] \
        || fail "unexpected permissions: $block"
}
