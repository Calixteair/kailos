#!/usr/bin/env bats
# SPEC-0001 AC-9: .githooks/pre-push with a temporary forbidden-strings list.

ENTRY="forbidden-token-xyz"

setup() {
    load ../test_helper
    new_repo "$BATS_TEST_TMPDIR/work"
    work="$BATS_TEST_TMPDIR/work"
    git init --quiet --bare "$BATS_TEST_TMPDIR/remote.git"
    git -C "$work" remote add origin "$BATS_TEST_TMPDIR/remote.git"
    git -C "$work" config core.hooksPath "$REPO_ROOT/.githooks"
    export XDG_CONFIG_HOME="$BATS_TEST_TMPDIR/xdg"
    list="$XDG_CONFIG_HOME/kailos-dev/forbidden-strings"
    mkdir -p "$(dirname "$list")"
    printf '%s\n' "$ENTRY" >"$list"
    printf 'clean\n' >"$work/base.txt"
    commit_all "$work" "base"
}

push() {
    run git -C "$work" push origin "$@"
}

# verifies: SPEC-0001/AC-9
@test "entry in a file blocks the push, naming commit and file:line, without echoing it" {
    printf 'line one\nsecret is %s here\n' "$ENTRY" >"$work/leak.txt"
    commit_all "$work" "add leak"
    short="$(git -C "$work" rev-parse --short HEAD)"
    push main
    assert_failure
    assert_output --partial "commit $short: leak.txt:2"
    refute_output --partial "$ENTRY"
    run git -C "$BATS_TEST_TMPDIR/remote.git" rev-parse --verify --quiet refs/heads/main
    assert_failure
}

# verifies: SPEC-0001/AC-9
@test "entry match is case-insensitive" {
    printf 'FORBIDDEN-TOKEN-XYZ\n' >"$work/leak.txt"
    commit_all "$work" "add leak"
    push main
    assert_failure
    assert_output --partial "leak.txt:1"
}

# verifies: SPEC-0001/AC-9
@test "entry in the commit message blocks the push as commit metadata" {
    printf 'ok\n' >"$work/f.txt"
    git -C "$work" add -A
    git -C "$work" -c core.hooksPath=/dev/null commit --quiet -m "mention $ENTRY"
    short="$(git -C "$work" rev-parse --short HEAD)"
    push main
    assert_failure
    assert_output --partial "commit $short: commit metadata"
    refute_output --partial "$ENTRY"
}

# verifies: SPEC-0001/AC-9
@test "entry in the author e-mail blocks the push as commit metadata" {
    printf 'ok\n' >"$work/f.txt"
    git -C "$work" add -A
    GIT_AUTHOR_EMAIL="$ENTRY@example.invalid" \
        git -C "$work" -c core.hooksPath=/dev/null commit --quiet -m "innocent"
    push main
    assert_failure
    assert_output --partial "commit metadata"
}

# verifies: SPEC-0001/AC-9
@test "first push of a new branch is checked" {
    printf 'a\n' >"$work/a.txt"
    commit_all "$work" "second"
    push main
    assert_success
    git -C "$work" checkout --quiet -b feature
    printf 'x %s\n' "$ENTRY" >"$work/leak.txt"
    commit_all "$work" "feature leak"
    push feature
    assert_failure
    assert_output --partial "leak.txt:1"
}

# verifies: SPEC-0001/AC-9
@test "only outgoing commits are checked on an existing branch" {
    printf 'x %s\n' "$ENTRY" >"$work/old.txt"
    commit_all "$work" "old leak"
    git -C "$work" -c core.hooksPath=/dev/null push --quiet origin main
    printf 'fine\n' >"$work/new.txt"
    commit_all "$work" "fine commit"
    push main
    assert_success
}

# verifies: SPEC-0001/AC-9
@test "list with blank and comment lines and a clean commit allows the push" {
    printf '# comment\n\n   \n%s\n# another\n' "$ENTRY" >"$list"
    printf 'nothing special\n' >"$work/ok.txt"
    commit_all "$work" "clean"
    push main
    assert_success
    run git -C "$BATS_TEST_TMPDIR/remote.git" rev-parse --verify --quiet refs/heads/main
    assert_success
}

# verifies: SPEC-0001/AC-9
@test "list with only blank and comment lines warns and allows the push" {
    printf '# comment\n\n' >"$list"
    printf 'whatever\n' >"$work/ok.txt"
    commit_all "$work" "clean"
    push main
    assert_success
    assert_output --partial "warning"
}

# verifies: SPEC-0001/AC-9
@test "missing list warns and allows the push" {
    rm "$list"
    printf 'x %s\n' "$ENTRY" >"$work/leak.txt"
    commit_all "$work" "leak but no list"
    push main
    assert_success
    assert_output --partial "warning: no forbidden-strings list"
}

# verifies: SPEC-0001/AC-9
@test "forced push over a remote sha unknown locally still scans the new commits" {
    git -C "$work" -c core.hooksPath=/dev/null push --quiet origin main
    git clone --quiet "$BATS_TEST_TMPDIR/remote.git" "$BATS_TEST_TMPDIR/other"
    printf 'elsewhere\n' >"$BATS_TEST_TMPDIR/other/e.txt"
    commit_all "$BATS_TEST_TMPDIR/other" "advance elsewhere"
    git -C "$BATS_TEST_TMPDIR/other" push --quiet origin main
    printf 'x %s\n' "$ENTRY" >"$work/leak.txt"
    commit_all "$work" "leak"
    push --force main
    assert_failure
    assert_output --partial "leak.txt:1"
    refute_output --partial "$ENTRY"
}

# verifies: SPEC-0001/AC-9
@test "a commit already present on another remote is still checked when pushing to origin" {
    git init --quiet --bare "$BATS_TEST_TMPDIR/second.git"
    git -C "$work" remote add second "$BATS_TEST_TMPDIR/second.git"
    printf 'x %s\n' "$ENTRY" >"$work/leak.txt"
    commit_all "$work" "leak"
    git -C "$work" -c core.hooksPath=/dev/null push --quiet second main
    push main
    assert_failure
    assert_output --partial "leak.txt:1"
}

# verifies: SPEC-0001/AC-9
@test "file names with pathspec magic and spaces are scanned" {
    printf 'x %s\n' "$ENTRY" >"$work/:(x).txt"
    printf 'y %s\n' "$ENTRY" >"$work/with space.txt"
    commit_all "$work" "odd names"
    push main
    assert_failure
    assert_output --partial ":(x).txt:1"
    assert_output --partial "with space.txt:1"
}

# verifies: SPEC-0001/AC-9
@test "binary file containing an entry blocks the push" {
    printf 'a\0b %s\0c\n' "$ENTRY" >"$work/blob.bin"
    commit_all "$work" "binary leak"
    push main
    assert_failure
    assert_output --partial "blob.bin: binary file matches"
    refute_output --partial "$ENTRY"
}

# verifies: SPEC-0001/AC-9
@test "entry in a file path blocks the push" {
    printf 'harmless\n' >"$work/dir-$ENTRY.txt"
    commit_all "$work" "path leak"
    push main
    assert_failure
    assert_output --partial ": path dir-"
}

# verifies: SPEC-0001/AC-9
@test "entry introduced by a merge resolution blocks the push" {
    printf 'one\n' >"$work/m.txt"
    commit_all "$work" "m base"
    git -C "$work" checkout --quiet -b side
    printf 'side\n' >"$work/m.txt"
    commit_all "$work" "side"
    git -C "$work" checkout --quiet main
    printf 'main\n' >"$work/m.txt"
    commit_all "$work" "main change"
    git -C "$work" -c core.hooksPath=/dev/null merge --no-commit side || true
    printf 'resolved %s\n' "$ENTRY" >"$work/m.txt"
    git -C "$work" add -A
    git -C "$work" -c core.hooksPath=/dev/null commit --quiet -m "merge"
    git -C "$work" -c core.hooksPath=/dev/null push --quiet origin side
    push main
    assert_failure
    assert_output --partial "m.txt:1"
}

# verifies: SPEC-0001/AC-9
@test "entry in an annotated tag message blocks the push" {
    git -C "$work" -c core.hooksPath=/dev/null push --quiet origin main
    git -C "$work" tag -a v1 -m "release $ENTRY"
    push v1
    assert_failure
    assert_output --partial "tag metadata"
    refute_output --partial "$ENTRY"
}

# verifies: SPEC-0001/AC-9
@test "deleting a remote branch is allowed" {
    git -C "$work" -c core.hooksPath=/dev/null push --quiet origin main:gone
    push --delete gone
    assert_success
}

# verifies: SPEC-0001/AC-9
@test "two refs in one push, one of them bad, refuse the push" {
    git -C "$work" checkout --quiet -b good
    printf 'fine\n' >"$work/g.txt"
    commit_all "$work" "good"
    git -C "$work" checkout --quiet -b bad main
    printf 'x %s\n' "$ENTRY" >"$work/leak.txt"
    commit_all "$work" "bad"
    push good bad
    assert_failure
    assert_output --partial "leak.txt:1"
    run git -C "$BATS_TEST_TMPDIR/remote.git" rev-parse --verify --quiet refs/heads/good
    assert_failure
}

# verifies: SPEC-0001/AC-9
@test "entry in a symlink target blocks the push" {
    ln -s "/somewhere/$ENTRY/file" "$work/lnk"
    commit_all "$work" "add link"
    short="$(git -C "$work" rev-parse --short HEAD)"
    push main
    assert_failure
    assert_output --partial "commit $short: symlink lnk"
    refute_output --partial "$ENTRY"
}

# verifies: SPEC-0001/AC-9
@test "a forbidden-strings path that is a directory blocks the push" {
    rm "$list"
    mkdir "$list"
    printf 'ok\n' >"$work/f.txt"
    commit_all "$work" "clean"
    push main
    assert_failure
    assert_output --partial "not a regular file"
}
