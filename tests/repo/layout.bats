#!/usr/bin/env bats
# SPEC-0001 AC-1 and AC-3 (edition): repository layout.

setup() {
    load ../test_helper
}

# verifies: SPEC-0001/AC-1
@test "required top-level files exist" {
    local f
    for f in LICENSE-MIT LICENSE-APACHE README.md CHANGELOG.md; do
        [[ -f "$REPO_ROOT/$f" ]] || fail "missing file: $f"
    done
}

# verifies: SPEC-0001/AC-1
@test "required top-level directories exist" {
    local d
    for d in core modules installer crates specs docs; do
        [[ -d "$REPO_ROOT/$d" ]] || fail "missing directory: $d"
    done
}

# verifies: SPEC-0001/AC-3
@test "workspace declares edition 2024" {
    run grep -E '^edition = "2024"' "$REPO_ROOT/Cargo.toml"
    assert_success
}
