#!/usr/bin/env bats
# SPEC-0001 AC-10: tools/check-links.sh. Fixtures are built at runtime so that
# no broken link is ever tracked in this repository.

setup() {
    load ../test_helper
    check="$REPO_ROOT/tools/check-links.sh"
    dir="$BATS_TEST_TMPDIR/repo"
    new_repo "$dir"
    mkdir -p "$dir/sub"
    echo "target" >"$dir/sub/exists.md"
}

add_doc() {
    printf '%s\n' "$2" >"$dir/$1"
    git -C "$dir" add -A
}

# verifies: SPEC-0001/AC-10
@test "broken relative link fails and names file and line" {
    add_doc doc.md $'# Title\n\ntext [gone](sub/missing.md) end'
    run "$check" "$dir"
    assert_failure
    assert_output --partial "doc.md:3: broken link: sub/missing.md"
}

# verifies: SPEC-0001/AC-10
@test "broken link in a subdirectory names the right file" {
    add_doc sub/page.md $'one\n[x](../nope.md)'
    run "$check" "$dir"
    assert_failure
    assert_output --partial "sub/page.md:2: broken link: ../nope.md"
}

# verifies: SPEC-0001/AC-10
@test "broken reference definition fails" {
    add_doc doc.md $'[id]: missing.md'
    run "$check" "$dir"
    assert_failure
    assert_output --partial "doc.md:1: broken link: missing.md"
}

# verifies: SPEC-0001/AC-10
@test "valid links, URLs and anchors pass" {
    add_doc doc.md $'[a](sub/exists.md) [b](sub/exists.md#top) [c](https://example.invalid/x)\n[d](#section) [e](mailto:a@example.invalid)'
    run "$check" "$dir"
    assert_success
    assert_output ""
}

# verifies: SPEC-0001/AC-10
@test "links inside code blocks and code spans are ignored" {
    add_doc doc.md $'```\n[x](missing.md)\n```\nuse `[y](missing2.md)` here'
    run "$check" "$dir"
    assert_success
}

# verifies: SPEC-0001/AC-10
@test "link to an existing but untracked file fails" {
    echo "private" >"$dir/local-only.md"
    add_doc doc.md $'[x](local-only.md)'
    git -C "$dir" rm --cached --quiet local-only.md 2>/dev/null || true
    run "$check" "$dir"
    assert_failure
    assert_output --partial "doc.md:1: broken link: local-only.md (not tracked)"
}

# verifies: SPEC-0001/AC-10
@test "link to a directory with a tracked file passes, with no tracked file fails" {
    mkdir -p "$dir/loose"
    echo "x" >"$dir/loose/untracked.md"
    add_doc doc.md $'[a](sub/) [b](sub) [c](loose/)'
    git -C "$dir" rm --cached --quiet -r loose
    run "$check" "$dir"
    assert_failure
    assert_output --partial "doc.md:1: broken link: loose/ (not tracked)"
    refute_output --partial "sub"
}

# verifies: SPEC-0001/AC-10
@test "link escaping the repository fails" {
    echo "outside" >"$BATS_TEST_TMPDIR/outside.md"
    add_doc sub/page.md $'[x](../../outside.md)'
    run "$check" "$dir"
    assert_failure
    assert_output --partial "sub/page.md:1: broken link: ../../outside.md (outside repository)"
}

# verifies: SPEC-0001/AC-10
@test "footnotes, parenthesised targets, //host and comments are not broken links" {
    echo "x" >"$dir/sub/a(b).md"
    add_doc doc.md $'text[^1]\n\n[^1]: note, see (maybe) later\n[p](sub/a(b).md)\n[q](//example.invalid/x)\n<!-- [c](gone.md) -->\n<!--\n[d](gone2.md)\n-->'
    run "$check" "$dir"
    assert_success
    assert_output ""
}

# verifies: SPEC-0001/AC-10
@test "long and tilde fences hide their content, nested fences included" {
    add_doc doc.md $'````md\n```\n[x](gone.md)\n```\n[y](gone2.md)\n````\n~~~\n[z](gone3.md)\n~~~'
    run "$check" "$dir"
    assert_success
    assert_output ""
}

# verifies: SPEC-0001/AC-10
@test "a link after a closed fence is checked again" {
    add_doc doc.md $'```\ninside\n```\n[x](gone.md)'
    run "$check" "$dir"
    assert_failure
    assert_output --partial "doc.md:4: broken link: gone.md"
}

# verifies: SPEC-0001/AC-10
@test "broken <a href> and <img src> fail, valid ones pass" {
    add_doc doc.md $'<a href="sub/exists.md">ok</a> <img src="sub/exists.md">\n<a href="gone.md">x</a>\n<img alt="i" src=\'gone2.png\'>'
    run "$check" "$dir"
    assert_failure
    assert_output --partial "doc.md:2: broken link: gone.md"
    assert_output --partial "doc.md:3: broken link: gone2.png"
    refute_output --partial "doc.md:1:"
}

# verifies: SPEC-0001/AC-10
@test "repository Markdown has no broken link" {
    run "$check" "$REPO_ROOT"
    assert_success
}
