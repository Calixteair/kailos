#!/usr/bin/env bats
# SPEC-0001 AC-4: deny.toml is operative. Real cargo-deny, licences only, run
# offline once the locked registry crates are fetched (setup_file).

setup_file() {
    load ../test_helper
    require_container
    # cargo-deny needs every locked crate, other targets included (cargo build
    # only fetches the host's), so fetch them once before the offline runs.
    (cd "$REPO_ROOT" && cargo fetch --locked >/dev/null 2>&1) || true
}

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

# Write a library crate named $1 with licence $2 in directory $3.
write_crate() {
    mkdir -p "$3/src"
    printf '[package]\nname = "%s"\nversion = "0.1.0"\nedition = "2024"\nlicense = "%s"\npublish = false\n' \
        "$1" "$2" >"$3/Cargo.toml"
    : >"$3/src/lib.rs"
}

# Add to the workspace copy a member depending on a crate with licence $1. The
# member is a new one, so the test does not depend on the existing manifests.
add_fixture_crate() {
    write_crate fixture-dependency "$1" "$ws/vendored/fixture-dependency"
    write_crate fixture-member MIT "$ws/crates/fixture-member"
    printf '\n[dependencies]\nfixture-dependency = { path = "../../vendored/fixture-dependency" }\n' \
        >>"$ws/crates/fixture-member/Cargo.toml"
}

# verifies: SPEC-0001/AC-4
@test "the unmodified workspace passes cargo deny check licenses" {
    cd "$ws"
    run cargo deny --offline check licenses
    assert_success
}

# verifies: SPEC-0001/AC-4
@test "a dependency with an accepted licence passes cargo deny check licenses" {
    add_fixture_crate "MIT"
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
