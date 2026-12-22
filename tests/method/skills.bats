#!/usr/bin/env bats
# SPEC-0002 AC-19: method skills.

setup() {
    load ../test_helper
    STEPS=(spec clarify plan tasks implement verify review)
}

# verifies: SPEC-0002/AC-19
@test "the seven SKILL.md exist with name equal to the directory" {
    local step name
    for step in "${STEPS[@]}"; do
        local file="$REPO_ROOT/.claude/skills/$step/SKILL.md"
        [[ -f "$file" ]] || fail "missing $file"
        name="$(sed -n 's/^name: *//p' "$file" | head -n 1)"
        assert_equal "$name" "$step"
    done
}

# verifies: SPEC-0002/AC-19
@test "every skill has a non-empty description" {
    local step desc
    for step in "${STEPS[@]}"; do
        desc="$(sed -n 's/^description: *//p' "$REPO_ROOT/.claude/skills/$step/SKILL.md" | head -n 1)"
        [[ -n "$desc" ]] || fail "empty description for $step"
    done
}

# verifies: SPEC-0002/AC-19
@test "AGENTS.md names every step" {
    local step
    for step in "${STEPS[@]}"; do
        grep -qF "\`/$step\`" "$REPO_ROOT/AGENTS.md" || fail "AGENTS.md does not name /$step"
    done
}
