#!/usr/bin/env bats
# SPEC-0002 AC-20: process guide; AC-9 prerequisite: stable principle IDs.

setup() {
    load ../test_helper
}

# verifies: SPEC-0002/AC-20
@test "the process guide has its seven sections" {
    local heading
    for heading in Tiers Circuit Gates "Spec lifecycle" Traceability "Pull requests and labels" Metrics; do
        grep -qxF "## $heading" "$REPO_ROOT/docs/process/README.md" || fail "missing section: $heading"
    done
}

# verifies: SPEC-0002/AC-20
@test "AGENTS.md links the process guide" {
    grep -qF '(docs/process/README.md)' "$REPO_ROOT/AGENTS.md"
}

# verifies: SPEC-0002/AC-9
@test "every principle of AGENTS.md has a unique ID" {
    # Sections 1 to 10; a principle may be inserted anywhere or removed, so
    # neither order nor gaps matter.
    local principles
    principles="$(awk '/^## /{on = ($2 ~ /^([1-9]|10|1b)\.$/)} on && /^- /' "$REPO_ROOT/AGENTS.md")"
    [[ -n "$principles" ]]
    run grep -vE '^- \*\*C-[1-9][0-9]*\*\* ' <<<"$principles"
    assert_output ""
    run bash -c 'grep -oE "^- \*\*C-[0-9]+" <<<"$1" | sort | uniq -d' _ "$principles"
    assert_output ""
}
