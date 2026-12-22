#!/usr/bin/env bats
# SPEC-0002 AC-17, AC-18: .claude/hooks/spec-gate.sh on temporary repositories.

HOOK="$BATS_TEST_DIRNAME/../../.claude/hooks/spec-gate.sh"

setup() {
    load ../test_helper
    if ! command -v jq >/dev/null 2>&1; then
        skip "needs jq (provided by the kailos-dev image)"
    fi
    work="$BATS_TEST_TMPDIR/work"
    new_repo "$work"
    printf 'x\n' >"$work/README"
    commit_all "$work" "base"
    export CLAUDE_PROJECT_DIR="$work"
}

# Check out branch $1 and write a spec numbered 0099 with status $2.
make_spec() {
    git -C "$work" checkout --quiet -b "$1"
    mkdir -p "$work/specs/0099-x"
    printf -- '---\nid: SPEC-0099\nstatus: %s\ntier: T2\n---\n\nstatus: approved\n' "$2" \
        >"$work/specs/0099-x/spec.md"
}

# Run the hook for a Write on path $1 (absolute, or relative to the repository).
gate() {
    local path="$1"
    [[ "$path" == /* ]] || path="$work/$path"
    run bash -c 'jq -n --arg p "$1" --arg c "$2" \
        "{tool_name:\"Write\",tool_input:{file_path:\$p},cwd:\$c}" | "$3"' _ "$path" "$work" "$HOOK"
}

# verifies: SPEC-0002/AC-17
@test "draft spec denies an edit under crates/, naming branch, spec and status" {
    make_spec feat/0099-x draft
    gate crates/x.rs
    assert_failure 2
    assert_output --partial "feat/0099-x"
    assert_output --partial "specs/0099-x/spec.md"
    assert_output --partial '"draft"'
    assert_output --partial "specs/ and docs/"
}

# verifies: SPEC-0002/AC-17
@test "clarified and superseded specs deny" {
    for s in clarified superseded bogus; do
        git -C "$work" checkout --quiet main
        git -C "$work" branch -D feat/0099-x 2>/dev/null || true
        make_spec feat/0099-x "$s"
        gate crates/x.rs
        assert_failure 2
        assert_output --partial "\"$s\""
    done
}

# verifies: SPEC-0002/AC-17
@test "status comment is stripped" {
    make_spec feat/0099-x "approved # gate 1 done"
    gate crates/x.rs
    assert_success
}

# verifies: SPEC-0002/AC-17
@test "missing spec denies" {
    git -C "$work" checkout --quiet -b feat/0099-x
    gate crates/x.rs
    assert_failure 2
    assert_output --partial "no spec found"
}

# verifies: SPEC-0002/AC-17
@test "approved, planned and implemented specs allow" {
    for s in approved planned implemented; do
        git -C "$work" checkout --quiet main
        git -C "$work" branch -D feat/0099-x 2>/dev/null || true
        make_spec feat/0099-x "$s"
        gate crates/x.rs
        assert_success
    done
}

# verifies: SPEC-0002/AC-17
@test "edits under specs/ and docs/ are allowed with a draft spec" {
    make_spec feat/0099-x draft
    gate specs/0099-x/spec.md
    assert_success
    gate docs/process/README.md
    assert_success
}

# verifies: SPEC-0002/AC-17
@test "docs/../crates/x.rs does not bypass the rule" {
    make_spec feat/0099-x draft
    gate "$work/docs/../crates/x.rs"
    assert_failure 2
}

# verifies: SPEC-0002/AC-17
@test "a symlink under docs/ pointing to crates/ does not bypass the rule" {
    make_spec feat/0099-x draft
    mkdir -p "$work/crates" "$work/docs"
    ln -s ../crates "$work/docs/link"
    gate docs/link/x.rs
    assert_failure 2
}

# verifies: SPEC-0002/AC-17
@test "notebook_path is checked like file_path" {
    make_spec feat/0099-x draft
    run bash -c 'jq -n --arg p "$1" "{tool_name:\"NotebookEdit\",tool_input:{notebook_path:\$p},cwd:\$p}" | "$2"' \
        _ "$work/n.ipynb" "$HOOK"
    assert_failure 2
}

# verifies: SPEC-0002/AC-18
@test "branch main and a branch without number allow" {
    gate crates/x.rs
    assert_success
    git -C "$work" checkout --quiet -b feat/no-number
    gate crates/x.rs
    assert_success
}

# verifies: SPEC-0002/AC-18
@test "detached HEAD allows" {
    make_spec feat/0099-x draft
    commit_all "$work" "spec"
    git -C "$work" checkout --quiet --detach
    gate crates/x.rs
    assert_success
}

# verifies: SPEC-0002/AC-17
@test "target outside any repository or in another repository is allowed" {
    make_spec feat/0099-x draft
    gate "$BATS_TEST_TMPDIR/elsewhere/x.rs"
    assert_success
    new_repo "$BATS_TEST_TMPDIR/other"
    git -C "$BATS_TEST_TMPDIR/other" checkout --quiet -b feat/0099-y
    gate "$BATS_TEST_TMPDIR/other/crates/x.rs"
    assert_success
}

# verifies: SPEC-0002/AC-17
@test "a linked worktree on its own branch is judged by its own branch" {
    make_spec feat/0099-x draft
    commit_all "$work" "spec"
    git -C "$work" worktree add --quiet -b feat/0098-y "$BATS_TEST_TMPDIR/wt"
    gate "$BATS_TEST_TMPDIR/wt/crates/x.rs"
    assert_failure 2
    assert_output --partial "feat/0098-y"
}

# verifies: SPEC-0002/AC-18
@test "malformed JSON and missing path allow with a warning" {
    make_spec feat/0099-x draft
    run bash -c 'printf "{not json" | "$1"' _ "$HOOK"
    assert_success
    assert_output --partial "warning"
    run bash -c 'printf "{\"tool_name\":\"Write\",\"tool_input\":{}}" | "$1"' _ "$HOOK"
    assert_success
    assert_output --partial "warning"
}

# verifies: SPEC-0002/AC-18
@test "without jq the hook warns and allows" {
    make_spec feat/0099-x draft
    run env PATH="$BATS_TEST_TMPDIR/nobin" "$BASH" "$HOOK" <<<'{}'
    assert_success
    assert_output --partial "jq not found"
}

# verifies: SPEC-0002/AC-17
@test ".claude/settings.json is valid JSON and registers the hook" {
    run jq -e '.hooks.PreToolUse[] | select(.matcher == "Edit|Write|NotebookEdit")
        | .hooks[] | select(.type == "command" and (.command | contains("spec-gate.sh")))' \
        "$REPO_ROOT/.claude/settings.json"
    assert_success
    [ -x "$REPO_ROOT/.claude/hooks/spec-gate.sh" ]
}

# verifies: SPEC-0002/AC-17
@test "two spec folders with the same number deny" {
    make_spec feat/0099-x approved
    mkdir -p "$work/specs/0099-a"
    cp "$work/specs/0099-x/spec.md" "$work/specs/0099-a/spec.md"
    gate crates/x.rs
    assert_failure 2
    assert_output --partial "several specs carry the number 0099"
}

# verifies: SPEC-0002/AC-17
@test "unusual slugs with a spec number are gated too" {
    local branch
    for branch in feat/0099-Signed feat/0099_x feat/0099-x.y someone/feat/0099-x; do
        git -C "$work" checkout --quiet main
        make_spec "$branch" draft
        gate crates/x.rs
        assert_failure 2
        git -C "$work" checkout --quiet main
        git -C "$work" branch --quiet -D "$branch"
    done
}

# verifies: SPEC-0002/AC-17
@test "a spec with Windows line endings is read correctly" {
    make_spec feat/0099-x approved
    sed -i 's/$/\r/' "$work/specs/0099-x/spec.md"
    gate crates/x.rs
    assert_success
}

# verifies: SPEC-0002/AC-18
@test "a target inside .git is allowed without noise" {
    make_spec feat/0099-x draft
    gate .git/info/exclude
    assert_success
    assert_output ""
}
