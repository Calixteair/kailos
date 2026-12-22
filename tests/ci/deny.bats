#!/usr/bin/env bats
# SPEC-0001 AC-4: deny.toml is operative. Real cargo-deny, licences only, so it
# works offline (path dependencies only).

setup() {
    load ../test_helper
    require_container
    ws="$BATS_TEST_TMPDIR/ws"
    mkdir -p "$ws"
    cp -R "$REPO_ROOT/crates" "$ws/crates"
    cp "$REPO_ROOT/Cargo.toml" "$REPO_ROOT/Cargo.lock" "$REPO_ROOT/deny.toml" \
        "$REPO_ROOT/rust-toolchain.toml" "$ws/"
    rm -rf "$ws/crates/"*/target
}

# Add a path-dependency crate with licence $1 to the workspace copy.
add_fixture_crate() {
    mkdir -p "$ws/vendored/fixture-gpl/src"
    cat >"$ws/vendored/fixture-gpl/Cargo.toml" <<TOML
[package]
name = "fixture-gpl"
version = "0.1.0"
edition = "2024"
license = "$1"
publish = false
TOML
    : >"$ws/vendored/fixture-gpl/src/lib.rs"
    local first
    first="$(find "$ws/crates" -name Cargo.toml | head -n 1)"
    printf '\n[dependencies]\nfixture-gpl = { path = "../../vendored/fixture-gpl" }\n' >>"$first"
}

# verifies: SPEC-0001/AC-4
@test "the unmodified workspace passes cargo deny check licenses" {
    cd "$ws"
    run cargo deny --offline check licenses
    assert_success
}

# verifies: SPEC-0001/AC-4
@test "a dependency with a refused licence fails cargo deny check licenses" {
    add_fixture_crate "GPL-3.0-only"
    cd "$ws"
    run cargo deny --offline check licenses
    assert_failure
    assert_output --partial "GPL-3.0-only"
}
