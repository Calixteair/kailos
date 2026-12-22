#!/usr/bin/env bats
# SPEC-0001 AC-7: tools/check-mermaid.sh. Fixtures are built at runtime so that
# no bad diagram is ever tracked. Structure tests run anywhere; rendering tests
# need podman and the mermaid-cli image, so they run on the host only.

# shellcheck disable=SC2016 # printf formats with literal backticks

setup() {
    load ../test_helper
    check="$REPO_ROOT/tools/check-mermaid.sh"
    dir="$BATS_TEST_TMPDIR/docs"
    mkdir -p "$dir"
}

require_render() {
    if [[ "${KAILOS_DEV_CONTAINER:-}" == 1 ]] || ! command -v podman >/dev/null 2>&1; then
        skip "needs podman on the host (run: just mermaid)"
    fi
}

# verifies: SPEC-0001/AC-7
@test "unclosed mermaid fence fails and names file and line" {
    printf '# T\n\ntext\n```mermaid\ngraph TD\n  A --> B\n' >"$dir/a.md"
    run "$check" --no-render "$dir"
    assert_failure
    assert_output --partial "a.md:4: unclosed mermaid block"
}

# verifies: SPEC-0001/AC-7
@test "unclosed indented and tilde fences fail" {
    printf '  ```mermaid\ngraph TD\n' >"$dir/a.md"
    printf '~~~mermaid\ngraph TD\n' >"$dir/b.md"
    run "$check" --no-render "$dir"
    assert_failure
    assert_output --partial "a.md:1: unclosed mermaid block"
    assert_output --partial "b.md:1: unclosed mermaid block"
}

# verifies: SPEC-0001/AC-7
@test "closed fences, other languages and nested examples pass" {
    printf '```mermaid\ngraph TD\n```\n```text\nplain\n```\n````md\n```mermaid\nnot parsed\n````\n' >"$dir/a.md"
    run "$check" --no-render "$dir"
    assert_success
    assert_output ""
}

# verifies: SPEC-0001/AC-7
@test "unclosed fence fails even without podman" {
    printf '```mermaid\ngraph TD\n' >"$dir/a.md"
    KAILOS_DEV_CONTAINER=1 run "$check" "$dir"
    assert_failure 1
    assert_output --partial "a.md:1: unclosed mermaid block"
}

# verifies: SPEC-0001/AC-7
@test "rendering: valid diagram passes, invalid diagram fails with its line" {
    require_render
    printf '# T\n\n```mermaid\ngraph TD\n  A --> B\n```\n' >"$dir/ok.md"
    run "$check" "$dir"
    assert_success
    printf '# T\n\n```mermaid\ngraph TD\n  A --> --> ((\n```\n' >"$dir/bad.md"
    run "$check" "$dir"
    assert_failure
    assert_output --partial "bad.md:3: mermaid parse error"
    refute_output --partial "ok.md"
}
