#!/usr/bin/env bats
# SPEC-0004: tools/triage-check.sh and `just forbidden-scan`. Fixtures are
# synthetic and copied to a temporary directory so that each test can break one.

setup() {
    load ../test_helper
    check="$REPO_ROOT/tools/triage-check.sh"
    work="$BATS_TEST_TMPDIR/work"
    mkdir -p "$work"
    cp -R "$BATS_TEST_DIRNAME/fixtures/." "$work/"
    list="$work/list.md"
    adrs="$work/adrs"
}

# Replace the first occurrence of $2 by $3 in file $1 (plain strings).
edit() {
    local content
    content="$(cat "$1")"
    printf '%s\n' "${content/"$2"/"$3"}" >"$1"
}

# verifies: SPEC-0004/AC-1
@test "clean list passes without ADRs" {
    run "$check" "$list"
    assert_success
    assert_output ""
}

# verifies: SPEC-0004/AC-2
@test "clean list and ADRs pass, a non-migrated ADR is a valid target" {
    run "$check" "$list" --adrs "$adrs"
    assert_success
    assert_output ""
}

# verifies: SPEC-0004/AC-1
@test "row without class fails and names the row" {
    edit "$list" "| 2 | 2030-01-02 | Beta | P |" "| 2 | 2030-01-02 | Beta |  |"
    run "$check" "$list"
    assert_failure 1
    assert_output --partial "row 2: class must be P, G or X"
}

# verifies: SPEC-0004/AC-1
@test "row with an unknown class fails" {
    edit "$list" "| Delta | X |" "| Delta | Q |"
    run "$check" "$list"
    assert_failure 1
    assert_output --partial "row 4: class must be P, G or X"
}

# verifies: SPEC-0004/AC-1
@test "row without OK fails and names the row" {
    edit "$list" "| ADR-0002 | ok |" "| ADR-0002 |  |"
    run "$check" "$list"
    assert_failure 1
    assert_output --partial "row 2: OK column is empty"
}

# verifies: SPEC-0004/AC-2
@test "row naming a missing ADR fails" {
    rm "$adrs"/0002-beta.md
    run "$check" "$list" --adrs "$adrs"
    assert_failure 1
    assert_output --partial "row 2: ADR-0002 has no file"
}

# verifies: SPEC-0004/AC-2
@test "migrated ADR named by no row fails" {
    cp "$adrs/0003-gamma.md" "$adrs/0006-extra.md"
    edit "$adrs/0006-extra.md" "id: ADR-0003" "id: ADR-0006"
    run "$check" "$list" --adrs "$adrs"
    assert_failure 1
    assert_output --partial "0006-extra.md: named by 0 rows"
}

# verifies: SPEC-0004/AC-2
@test "migrated ADR named by two rows fails" {
    edit "$list" "| ADR-0001 |" "| ADR-0002 |"
    run "$check" "$list" --adrs "$adrs"
    assert_failure 1
    assert_output --partial "0002-beta.md: named by 2 rows"
}

# verifies: SPEC-0004/AC-2
@test "X row naming an ADR fails" {
    edit "$list" "| — |  | ok |" "| — | ADR-0001 | ok |"
    run "$check" "$list" --adrs "$adrs"
    assert_failure 1
    assert_output --partial "row 4: class X must not name an ADR"
}

# verifies: SPEC-0004/AC-4
@test "G wording differing from the Decision outcome fails" {
    edit "$adrs/0003-gamma.md" "sorted by colour" "sorted by size"
    run "$check" "$list" --adrs "$adrs"
    assert_failure 1
    assert_output --partial "row 3: wording differs from the Decision outcome of 0003-gamma.md"
}

# verifies: SPEC-0004/AC-4
@test "G wording present only outside the Decision outcome fails" {
    edit "$adrs/0003-gamma.md" "## Decision outcome
Gamma widgets are sorted by colour before packing." "## Decision outcome
Something else.

## Context
Gamma widgets are sorted by colour before packing."
    run "$check" "$list" --adrs "$adrs"
    assert_failure 1
    assert_output --partial "row 3: wording differs"
}

# verifies: SPEC-0004/AC-5
@test "superseded ADR missing from the replacement's supersedes fails" {
    edit "$adrs/0005-zeta.md" "supersedes: ADR-0004" "supersedes: null"
    run "$check" "$list" --adrs "$adrs"
    assert_failure 1
    assert_output --partial "0005-zeta.md: supersedes does not list ADR-0004"
}

# verifies: SPEC-0004/AC-5
@test "supersedes list form is accepted" {
    edit "$adrs/0005-zeta.md" "supersedes: ADR-0004" "supersedes: [ADR-0004,ADR-0001]"
    edit "$adrs/0001-alpha.md" "status: accepted" "status: superseded by ADR-0005"
    run "$check" "$list" --adrs "$adrs"
    assert_success
}

# verifies: SPEC-0004/AC-7
@test "frozen log pointing to docs/decisions passes" {
    run "$check" "$list" --frozen "$work/frozen.md"
    assert_success
}

# verifies: SPEC-0004/AC-7
@test "log without the frozen header fails" {
    run "$check" "$list" --frozen "$work/unfrozen.md"
    assert_failure 1
    assert_output --partial "unfrozen.md: no line saying the log is frozen"
}

# verifies: SPEC-0004/AC-1
@test "P row with an empty English wording fails" {
    edit "$list" "| Beta widgets travel by sailing boat. |" "|  |"
    run "$check" "$list"
    assert_failure 1
    assert_output --partial "row 2: class P needs an English wording"
}

# verifies: SPEC-0004/AC-1
@test "G row with an empty English wording fails" {
    edit "$list" "| Gamma widgets are sorted by colour   before packing. |" "|  |"
    run "$check" "$list"
    assert_failure 1
    assert_output --partial "row 3: class G needs an English wording"
}

# verifies: SPEC-0004/AC-1
@test "list without any table row fails" {
    printf '# Nothing here\n\nNot a row.\n' >"$list"
    run "$check" "$list"
    assert_failure 1
    assert_output --partial "no table row found"
}

# verifies: SPEC-0004/AC-1
@test "duplicate row numbers fail" {
    edit "$list" "| 2 | 2030-01-02 |" "| 1 | 2030-01-02 |"
    run "$check" "$list"
    assert_failure 1
    assert_output --partial "row 1: duplicate row number"
}

# verifies: SPEC-0004/AC-1
@test "rows without padding, CRLF lines and a missing final newline are read" {
    printf '|1|2030-01-01|Alpha|P||Alpha widgets are stored in blue crates.|ADR-0001|ok|\r\n|2|2030-01-02|Beta|Q||x||ok|' >"$list"
    run "$check" "$list"
    assert_failure 1
    assert_output "triage-check: row 2: class must be P, G or X"
}

# verifies: SPEC-0004/AC-1
@test "CRLF list and CRLF ADRs pass" {
    sed -i 's/$/\r/' "$list" "$adrs"/*.md
    run "$check" "$list" --adrs "$adrs"
    assert_success
    assert_output ""
}

# verifies: SPEC-0004/AC-3
@test "row date differing from a migrated ADR fails without printing dates" {
    edit "$adrs/0002-beta.md" "date: 2030-01-02" "date: 2031-02-03"
    run "$check" "$list" --adrs "$adrs"
    assert_failure 1
    assert_output "triage-check: row 2: date differs from ADR-0002"
}

# verifies: SPEC-0004/AC-3
@test "a non-migrated ADR is exempt from the date check" {
    edit "$adrs/0001-alpha.md" "date: 2030-01-01" "date: 2020-05-05"
    run "$check" "$list" --adrs "$adrs"
    assert_success
}

# verifies: SPEC-0004/AC-4
@test "P wording differing from the Decision outcome fails" {
    edit "$adrs/0002-beta.md" "sailing boat" "rowing boat"
    run "$check" "$list" --adrs "$adrs"
    assert_failure 1
    assert_output --partial "row 2: wording differs from the Decision outcome of 0002-beta.md"
}

# verifies: SPEC-0004/AC-4
@test "a non-migrated ADR is exempt from the wording check" {
    edit "$adrs/0001-alpha.md" "blue crates" "red crates"
    run "$check" "$list" --adrs "$adrs"
    assert_success
}

# verifies: SPEC-0004/AC-4
@test "extra text in the Decision outcome fails" {
    edit "$adrs/0003-gamma.md" "before packing." "before packing. And more."
    run "$check" "$list" --adrs "$adrs"
    assert_failure 1
    assert_output --partial "row 3: wording differs"
}

# verifies: SPEC-0004/AC-5
@test "ADR listed in supersedes but not superseded fails" {
    edit "$adrs/0005-zeta.md" "supersedes: ADR-0004" "supersedes: [ADR-0004, ADR-0001]"
    run "$check" "$list" --adrs "$adrs"
    assert_failure 1
    assert_output "triage-check: 0001-alpha.md: status is not superseded by ADR-0005"
}

# verifies: SPEC-0004/AC-7
@test "a line saying the log is not frozen fails" {
    printf 'Not frozen yet, see docs/decisions/.\n' >"$work/notfrozen.md"
    run "$check" "$list" --frozen "$work/notfrozen.md"
    assert_failure 1
}

# verifies: internal — usage errors
@test "usage errors exit 2" {
    run "$check"
    assert_failure 2
    run "$check" "$list" --bogus
    assert_failure 2
    run "$check" "$list" --adrs "$work/missing"
    assert_failure 2
}

# verifies: SPEC-0004/AC-4
@test "output never contains a decision wording" {
    edit "$adrs/0003-gamma.md" "sorted by colour" "sorted by size"
    rm "$adrs"/0002-beta.md
    edit "$list" "| ADR-0001 | ok |" "| ADR-0001 |  |"
    run "$check" "$list" --adrs "$adrs" --frozen "$work/unfrozen.md"
    assert_failure 1
    refute_output --partial "widgets"
    refute_output --partial "Gamma"
    refute_output --partial "Beta"
}

# verifies: SPEC-0004/AC-6
@test "forbidden-scan reports file:line only and never the entry" {
    require_container
    local repo="$BATS_TEST_TMPDIR/repo" entry="zq""xw-entry"
    new_repo "$repo"
    copy_from_repo "$repo" justfile
    printf 'clean\nleaks the %s here\n' "$entry" >"$repo/notes.txt"
    commit_all "$repo" "baseline"
    mkdir -p "$BATS_TEST_TMPDIR/xdg/kailos-dev"
    printf '%s\n' "$entry" >"$BATS_TEST_TMPDIR/xdg/kailos-dev/forbidden-strings"
    export XDG_CONFIG_HOME="$BATS_TEST_TMPDIR/xdg"
    cd "$repo"
    run just forbidden-scan
    assert_failure 1
    assert_output --partial "notes.txt:2"
    refute_output --partial "$entry"
}

# verifies: SPEC-0004/AC-6
@test "forbidden-scan passes without a match and fails without the list" {
    require_container
    local repo="$BATS_TEST_TMPDIR/repo"
    new_repo "$repo"
    copy_from_repo "$repo" justfile
    echo clean >"$repo/notes.txt"
    commit_all "$repo" "baseline"
    mkdir -p "$BATS_TEST_TMPDIR/xdg/kailos-dev"
    echo "zq""xw-entry" >"$BATS_TEST_TMPDIR/xdg/kailos-dev/forbidden-strings"
    export XDG_CONFIG_HOME="$BATS_TEST_TMPDIR/xdg"
    cd "$repo"
    run just forbidden-scan
    assert_success
    rm "$XDG_CONFIG_HOME/kailos-dev/forbidden-strings"
    run just forbidden-scan
    assert_failure
}


# Repository with the justfile, a baseline commit and a one-entry list in a temporary XDG_CONFIG_HOME.
scan_repo() {
    repo="$BATS_TEST_TMPDIR/repo"
    entry="zq""xw-entry"
    new_repo "$repo"
    copy_from_repo "$repo" justfile
    echo clean >"$repo/notes.txt"
    commit_all "$repo" "baseline"
    mkdir -p "$BATS_TEST_TMPDIR/xdg/kailos-dev"
    printf '# comment\n\n%s\n' "$entry" >"$BATS_TEST_TMPDIR/xdg/kailos-dev/forbidden-strings"
    export XDG_CONFIG_HOME="$BATS_TEST_TMPDIR/xdg"
    cd "$repo"
}

# verifies: SPEC-0004/AC-6
@test "forbidden-scan sees an untracked file" {
    require_container
    scan_repo
    printf 'a\nthe %s\n' "$entry" >"$repo/new.txt"
    run just forbidden-scan
    assert_failure 1
    assert_output --partial "new.txt:2"
    refute_output --partial "$entry"
}

# verifies: SPEC-0004/AC-6
@test "forbidden-scan sees a file whose path holds an entry" {
    require_container
    scan_repo
    echo clean >"$repo/dir-$entry.txt"
    run just forbidden-scan
    assert_failure 1
    assert_output --partial "dir-"
}

# verifies: SPEC-0004/AC-6
@test "forbidden-scan sees a staged blob whose working copy is clean" {
    require_container
    scan_repo
    echo "the $entry" >"$repo/notes.txt"
    git -C "$repo" add notes.txt
    echo clean >"$repo/notes.txt"
    run just forbidden-scan
    assert_failure 1
    assert_output --partial "notes.txt:1"
    refute_output --partial "$entry"
}

# verifies: SPEC-0004/AC-6
@test "forbidden-scan sees a binary file" {
    require_container
    scan_repo
    printf '\0%s\0' "$entry" >"$repo/blob.bin"
    run just forbidden-scan
    assert_failure 1
    assert_output --partial "blob.bin"
}
