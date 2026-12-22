#!/usr/bin/env bats
# SPEC-0001 AC-2: README sections.

setup() {
    load ../test_helper
}

# verifies: SPEC-0001/AC-2
@test "README has the five sections, in order" {
    local expected=$'What it is\nStatus\nInstall\nContributing\nLicense'
    local actual
    actual="$(grep -E '^## ' "$REPO_ROOT/README.md" | sed 's/^## //')"
    assert_equal "$actual" "$expected"
}
