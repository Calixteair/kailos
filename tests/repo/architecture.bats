#!/usr/bin/env bats
# SPEC-0001 AC-7: public architecture pages. Mermaid parsing itself is checked
# by `just mermaid` on the host.

setup() {
    load ../test_helper
    arch="$REPO_ROOT/docs/architecture"
}

# verifies: SPEC-0001/AC-7
@test "README.md and overview.md exist" {
    [[ -f "$arch/README.md" ]]
    [[ -f "$arch/overview.md" ]]
}

# verifies: SPEC-0001/AC-7
@test "every page starts with a level-1 title" {
    local page
    for page in "$arch"/*.md; do
        run grep -m1 -E '^# .+' "$page"
        assert_success
    done
}

# verifies: SPEC-0001/AC-7
@test "headings contain no accented French characters" {
    local page
    for page in "$arch"/*.md; do
        run grep -nE '^#+ .*[àâçéèêëîïôûùüÿœÀÂÇÉÈÊËÎÏÔÛÙÜŒ]' "$page"
        [[ "$status" -eq 1 ]] || fail "accented heading in $page: $output"
    done
}

# verifies: SPEC-0001/AC-7
@test "every mermaid fence is closed" {
    run "$REPO_ROOT/tools/check-mermaid.sh" --no-render "$arch"
    assert_success
    assert_output ""
}
