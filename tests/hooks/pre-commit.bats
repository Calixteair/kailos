#!/usr/bin/env bats
# SPEC-0001 AC-5: .githooks/pre-commit in a temporary repository.
# shellcheck disable=SC2016 # script bodies are written literally on purpose

setup() {
    load ../test_helper
    require_container
    repo="$BATS_TEST_TMPDIR/repo"
    new_repo "$repo"
    copy_from_repo "$repo" justfile tools .githooks Cargo.toml Cargo.lock crates \
        rust-toolchain.toml rustfmt.toml clippy.toml
    rm -rf "$repo/crates/kailos/tests"
    printf '/target/\n.kailos-precommit-*/\n' >"$repo/.gitignore"
    commit_all "$repo" "baseline"
    git -C "$repo" config core.hooksPath .githooks
    export KAILOS_DEV_CONTAINER=1
}

# Write an executable shell script $1 with body $2 into the repository.
write_script() {
    printf '#!/usr/bin/env bash\n%s\n' "$2" >"$repo/$1"
}

try_commit() {
    run git -C "$repo" commit --quiet -m "change"
}

# verifies: SPEC-0001/AC-5
@test "mis-formatted Rust is refused and fmt-check is named" {
    printf 'fn   odd( ){  }\n' >>"$repo/crates/kailos/src/main.rs"
    git -C "$repo" add -A
    try_commit
    assert_failure
    assert_output --partial "pre-commit: fmt-check failed"
}

# verifies: SPEC-0001/AC-5
@test "Rust with a clippy error is refused and clippy is named" {
    printf '\n/// Doc.\npub fn first(v: &[u8]) -> u8 {\n    *v.first().unwrap()\n}\n' \
        >>"$repo/crates/kailos/src/main.rs"
    git -C "$repo" add -A
    try_commit
    assert_failure
    assert_output --partial "pre-commit: clippy failed"
    refute_output --partial "pre-commit: fmt-check failed"
}

# verifies: SPEC-0001/AC-5
@test "shell script with a shellcheck error is refused and shellcheck is named" {
    write_script bad.sh 'echo $1'
    git -C "$repo" add -A
    try_commit
    assert_failure
    assert_output --partial "pre-commit: shellcheck failed"
}

# verifies: SPEC-0001/AC-5
@test "shellcheck checks the staged version, not the working tree" {
    write_script bad.sh 'echo $1'
    git -C "$repo" add -A
    write_script bad.sh 'echo "$1"'
    try_commit
    assert_failure
    assert_output --partial "pre-commit: shellcheck failed"
}

# verifies: SPEC-0001/AC-5
@test "a clean Rust and shell change is committed" {
    printf '\n/// Doc.\npub fn answer() -> u8 {\n    42\n}\n' >>"$repo/crates/kailos/src/main.rs"
    write_script good.sh 'echo "$1"'
    git -C "$repo" add -A
    try_commit
    assert_success
    run git -C "$repo" log --format=%s -1
    assert_output "change"
}

# verifies: SPEC-0001/AC-5
@test "a change without Rust or shell files skips the checks" {
    printf 'hello\n' >"$repo/notes.txt"
    git -C "$repo" add -A
    try_commit
    assert_success
}

# verifies: SPEC-0001/AC-5
@test "bad Rust staged then fixed only in the working tree is refused" {
    local main="$repo/crates/kailos/src/main.rs"
    cp "$main" "$BATS_TEST_TMPDIR/main.rs.orig"
    printf '\n/// Doc.\npub fn first(v: &[u8]) -> u8 {\n  *v.first().unwrap()\n}\n' >>"$main"
    git -C "$repo" add -A
    cp "$BATS_TEST_TMPDIR/main.rs.orig" "$main"
    try_commit
    assert_failure
    assert_output --partial "pre-commit: fmt-check failed"
}

# verifies: SPEC-0001/AC-5
@test "clean staged Rust is accepted while the working tree is broken" {
    local main="$repo/crates/kailos/src/main.rs"
    printf '\n/// Doc.\npub fn answer() -> u8 {\n    42\n}\n' >>"$main"
    git -C "$repo" add -A
    printf 'fn   odd( ){  }\n' >>"$main"
    try_commit
    assert_success
}

# verifies: SPEC-0001/AC-5
@test "a staged script may source a tracked library that is not staged" {
    mkdir -p "$repo/tools"
    printf '#!/usr/bin/env bash\nlib_fn() { echo ok; }\n' >"$repo/tools/lib.sh"
    commit_all "$repo" "add lib"
    printf '\n# touched\n' >>"$repo/tools/lib.sh"
    write_script user.sh 'source tools/lib.sh
lib_fn'
    git -C "$repo" add user.sh
    try_commit
    assert_success
}

# verifies: SPEC-0001/AC-5
@test "deleting a Rust file triggers the Rust checks" {
    printf 'pub fn gone() {}\n' >"$repo/crates/kailos/src/gone.rs"
    printf 'mod gone;\n' >>"$repo/crates/kailos/src/main.rs"
    commit_all "$repo" "add module"
    git -C "$repo" rm --quiet -f crates/kailos/src/gone.rs
    try_commit
    assert_failure
    assert_output --partial "pre-commit: clippy failed"
}

# verifies: SPEC-0001/AC-5
@test "the snapshot directory is removed after a failing run" {
    write_script bad.sh 'echo $1'
    git -C "$repo" add -A
    try_commit
    assert_failure
    run find "$repo" -maxdepth 1 -name '.kailos-precommit-*'
    assert_output ""
}

# verifies: SPEC-0001/AC-5
@test "renaming a Rust file away triggers the Rust checks" {
    printf 'pub fn gone() {}\n' >"$repo/crates/kailos/src/gone.rs"
    printf 'mod gone;\n' >>"$repo/crates/kailos/src/main.rs"
    commit_all "$repo" "add module"
    git -C "$repo" mv crates/kailos/src/gone.rs gone.txt
    try_commit
    assert_failure
    assert_output --partial "pre-commit: clippy failed"
}
