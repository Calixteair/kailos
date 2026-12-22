#!/usr/bin/env bats
# SPEC-0001 AC-6: workflows run on forks without any secret.

setup() {
    load ../test_helper
    wf="$REPO_ROOT/.github/workflows"
    ci="$wf/ci.yml"
}


# verifies: SPEC-0001/AC-6
@test "at least one workflow exists" {
    compgen -G "$wf/*.yml" >/dev/null
}

# verifies: SPEC-0001/AC-6
@test "no workflow uses pull_request_target" {
    local f
    for f in "$wf"/*.yml; do
        run bash -c "sed 's/[[:space:]]*#.*\$//' '$f' | grep -n 'pull_request_target'"
        assert_failure || fail "pull_request_target in $f"
    done
}

# verifies: SPEC-0001/AC-6
@test "no workflow references secrets in any form" {
    local f
    for f in "$wf"/*.yml; do
        run bash -c "sed 's/[[:space:]]*#.*\$//' '$f' | grep -nw 'secrets'"
        assert_failure || fail "secret reference in $f"
    done
}

# Workflow $1 without comments.
strip_comments() {
    sed 's/[[:space:]]*#.*$//' "$1"
}

# verifies: SPEC-0001/AC-6
@test "top-level permissions are read scopes only and include contents: read" {
    local f block line
    for f in "$wf"/*.yml; do
        block="$(strip_comments "$f" | awk '/^permissions:/{p=1;next} p&&/^[^[:space:]]/{p=0} p&&NF{print}')"
        [[ "$block" == *$'  contents: read'* || "$block" == '  contents: read' ]] \
            || fail "$f: permissions lack 'contents: read': $block"
        while IFS= read -r line; do
            [[ "$line" =~ ^[[:space:]]{2}[a-z-]+:[[:space:]]read$ ]] \
                || fail "$f: permission is not a plain '<scope>: read': $line"
        done <<<"$block"
    done
}

# verifies: SPEC-0001/AC-6
@test "no job-level permissions block" {
    local f
    for f in "$wf"/*.yml; do
        run bash -c "sed 's/[[:space:]]*#.*\$//' '$f' | grep -nE '^[[:space:]]+permissions:'"
        assert_failure || fail "job-level permissions in $f"
    done
}

# verifies: SPEC-0001/AC-6
@test "no write permission anywhere" {
    local f
    for f in "$wf"/*.yml; do
        run bash -c "sed 's/[[:space:]]*#.*\$//' '$f' | grep -nE ':[[:space:]]*write(-all)?[[:space:]]*\$'"
        assert_failure || fail "write permission in $f"
    done
}

# verifies: SPEC-0001/AC-6
@test "every action is pinned to a 40-hex commit SHA" {
    local f line
    for f in "$wf"/*.yml; do
        while IFS= read -r line; do
            [[ "$line" =~ uses:[[:space:]]*[^@[:space:]]+@[0-9a-f]{40}$ ]] \
                || fail "unpinned action in $f: $line"
        done < <(strip_comments "$f" | grep -E '^[[:space:]-]*uses:' || true)
    done
}

# verifies: SPEC-0001/AC-6
@test "every checkout sets persist-credentials: false" {
    local f n_checkout n_ok
    for f in "$wf"/*.yml; do
        n_checkout="$(strip_comments "$f" | grep -cE 'uses:[[:space:]]*actions/checkout@' || true)"
        n_ok="$(strip_comments "$f" | grep -cE '^[[:space:]]+persist-credentials:[[:space:]]*false$' || true)"
        [[ "$n_checkout" -eq "$n_ok" ]] || fail "$f: $n_checkout checkouts, $n_ok with persist-credentials: false"
    done
}

# verifies: SPEC-0001/AC-6
@test "ci.yml triggers on pull_request" {
    run bash -c "sed 's/[[:space:]]*#.*\$//' '$ci' | grep -E '^  pull_request:'"
    assert_success
}

# verifies: SPEC-0001/AC-6
@test "ci.yml checks out the full history" {
    run grep -E '^\s+fetch-depth: 0' "$ci"
    assert_success
}

# verifies: SPEC-0001/AC-6
@test "ci.yml runs just ci-local" {
    run grep -E '^\s+run: just ci-local\s*$' "$ci"
    assert_success
}
