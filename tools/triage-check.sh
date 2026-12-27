#!/usr/bin/env bash
# Check the scoping triage list (SPEC-0004) against the ADRs it produced.
#
# Usage: tools/triage-check.sh <list.md> [--adrs DIR] [--frozen LOG]
#
# Table rows are the lines starting with `| <number> |`; columns: #, date,
# decision, class, remark, English wording, ADR, OK.
#   always   AC-1  at least one row, unique row numbers, class is P, G or X,
#                  OK is not empty, P/G rows have an English wording
#   --adrs   AC-2  P/G rows name an existing ADR of DIR, every ADR with
#                  `scoping-migration: true` is named by exactly one row,
#                  X rows name no ADR
#            AC-3  the row date equals the `date:` of a migrated ADR
#            AC-4  the wording of a P/G row naming a migrated ADR equals the ADR's `## Decision
#                  outcome` section (up to the next `##`/`###`, whitespace-
#                  normalised)
#            AC-5  an ADR `superseded by ADR-X` is listed in X's `supersedes`,
#                  and every ADR listed there is `superseded by ADR-X`
#   --frozen AC-7  the log has a line starting with "Frozen" (case-insensitive,
#                  optional `> ` and `**`) that points to docs/decisions/, e.g.
#                  `Frozen on YYYY-MM-DD: new decisions are ADRs in docs/decisions/.`
# Messages name row numbers and files only, never decision text.
# Exit codes: 0 clean, 1 problems found (one line each, on stderr), 2 usage.
set -euo pipefail

problems=0
declare -A named=()
declare -A row_seen=()

problem() {
    echo "triage-check: $*" >&2
    problems=$((problems + 1))
}

usage() {
    echo "usage: triage-check.sh <list.md> [--adrs DIR] [--frozen LOG]" >&2
    exit 2
}

trim() {
    local s="$1"
    s="${s#"${s%%[![:space:]]*}"}"
    printf '%s' "${s%"${s##*[![:space:]]}"}"
}

# Collapse every run of whitespace (newlines included) into one space.
normalise() { tr -s '[:space:]' ' ' | sed -e 's/^ //' -e 's/ $//'; }

# Value of a front-matter key of file $1 (comment and surrounding blanks removed).
fm_field() {
    local value
    value="$(awk -v key="$2" '
        { sub(/\r$/, "") }
        NR == 1 && $0 != "---" { exit }
        /^---$/ { n++; if (n == 2) exit; next }
        n == 1 && index($0, key ":") == 1 { sub(/^[^:]*:[ \t]*/, ""); sub(/[ \t]+#.*$/, ""); print; exit }
    ' "$1")"
    trim "$value"
}

# Text of the `## Decision outcome` section of file $1, whitespace-normalised.
outcome_section() {
    awk '
        { sub(/\r$/, "") }
        /^## / || /^### / { on = ($0 == "## Decision outcome"); next }
        on' "$1" | normalise
}

# The single file DIR/NNNN-*.md for ADR id $2 ("ADR-NNNN") in $1, or nothing.
adr_file() {
    local matches
    matches=("$1/${2#ADR-}"-*.md)
    if [[ ${#matches[@]} -eq 1 && -f "${matches[0]}" ]]; then
        printf '%s' "${matches[0]}"
    fi
}

check_adr_ref() {
    local row="$1" class="$2" wording="$3" adr="$4" dir="$5" date="$6" file
    if [[ "$class" == X ]]; then
        [[ -z "$adr" ]] || problem "row $row: class X must not name an ADR"
        return 0
    fi
    [[ "$class" == P || "$class" == G ]] || return 0
    if [[ ! "$adr" =~ ^ADR-[0-9]{4}$ ]]; then
        problem "row $row: class $class needs an ADR column of the form ADR-NNNN"
        return 0
    fi
    named[$adr]=$((${named[$adr]:-0} + 1))
    file="$(adr_file "$dir" "$adr")"
    if [[ -z "$file" ]]; then
        problem "row $row: $adr has no file in $dir"
        return 0
    fi
    # An ADR written before the migration has its own wording: only migrated ones are compared.
    [[ "$(fm_field "$file" scoping-migration)" == true ]] || return 0
    if [[ "$(outcome_section "$file")" != "$(printf '%s' "$wording" | normalise)" ]]; then
        problem "row $row: wording differs from the Decision outcome of $(basename "$file")"
    fi
    if [[ "$(fm_field "$file" date)" != "$date" ]]; then
        problem "row $row: date differs from $adr"
    fi
}

check_row() {
    local row="$1" class="$2" wording="$3" adr="$4" ok="$5" dir="$6" date="$7"
    if [[ "$class" != P && "$class" != G && "$class" != X ]]; then
        problem "row $row: class must be P, G or X"
    fi
    [[ -n "$ok" ]] || problem "row $row: OK column is empty"
    if [[ ( "$class" == P || "$class" == G ) && -z "$wording" ]]; then
        problem "row $row: class $class needs an English wording"
    fi
    if [[ -n "$dir" ]]; then
        check_adr_ref "$row" "$class" "$wording" "$adr" "$dir" "$date"
    fi
}

check_rows() {
    local list="$1" dir="$2" line num count=0
    local -a cols
    while IFS= read -r line || [[ -n "$line" ]]; do
        line="${line%$'\r'}"
        [[ "$line" =~ ^\|[[:space:]]*[0-9]+[[:space:]]*\| ]] || continue
        IFS='|' read -r -a cols <<<"$line"
        num="$(trim "${cols[1]}")"
        count=$((count + 1))
        if [[ -n "${row_seen[$((10#$num))]:-}" ]]; then
            problem "row $num: duplicate row number"
        fi
        row_seen[$((10#$num))]=1
        check_row "$num" "$(trim "${cols[4]:-}")" "$(trim "${cols[6]:-}")" \
            "$(trim "${cols[7]:-}")" "$(trim "${cols[8]:-}")" "$dir" "$(trim "${cols[2]:-}")"
    done <"$list"
    [[ "$count" -gt 0 ]] || problem "$list: no table row found"
}

check_migrated_named_once() {
    local file="$1" id count
    [[ "$(fm_field "$file" scoping-migration)" == true ]] || return 0
    id="$(fm_field "$file" id)"
    count="${named[$id]:-0}"
    [[ "$count" -eq 1 ]] || problem "$(basename "$file"): named by $count rows, expected exactly 1"
}

# Words of the `supersedes` field of file $1 ("[ADR-a, ADR-b]" or "ADR-a").
supersedes_list() { fm_field "$1" supersedes | tr '[],' '   ' | sed 's/^ *null *$//'; }

check_supersession() {
    local file="$1" dir="$2" status new new_file
    status="$(fm_field "$file" status)"
    [[ "$status" =~ ^superseded\ by\ (ADR-[0-9]{4})$ ]] || return 0
    new="${BASH_REMATCH[1]}"
    new_file="$(adr_file "$dir" "$new")"
    if [[ -z "$new_file" ]]; then
        problem "$(basename "$file"): superseded by $new, which has no file"
        return 0
    fi
    [[ " $(supersedes_list "$new_file") " == *" $(fm_field "$file" id) "* ]] \
        || problem "$(basename "$new_file"): supersedes does not list $(fm_field "$file" id)"
}

# Every ADR listed in `supersedes` of $1 must be `superseded by` $1.
check_supersedes_reverse() {
    local file="$1" dir="$2" id old old_file
    id="$(fm_field "$file" id)"
    for old in $(supersedes_list "$file"); do
        old_file="$(adr_file "$dir" "$old")"
        if [[ -z "$old_file" ]]; then
            problem "$(basename "$file"): supersedes $old, which has no file"
        elif [[ "$(fm_field "$old_file" status)" != "superseded by $id" ]]; then
            problem "$(basename "$old_file"): status is not superseded by $id"
        fi
    done
}

check_adrs() {
    local dir="$1" file
    for file in "$dir"/[0-9][0-9][0-9][0-9]-*.md; do
        [[ -f "$file" ]] || continue
        check_migrated_named_once "$file"
        check_supersession "$file" "$dir"
        check_supersedes_reverse "$file" "$dir"
    done
}

check_frozen() {
    local log="$1"
    if ! awk '{ sub(/\r$/, "") }
        tolower($0) ~ /^(> )?\*?\*?frozen/ && index($0, "docs/decisions/") { found = 1 }
        END { exit !found }' "$log"; then
        problem "$log: no line saying the log is frozen and pointing to docs/decisions/"
    fi
}

main() {
    local list="" adrs="" frozen=""
    while [[ $# -gt 0 ]]; do
        case "$1" in
            --adrs) [[ $# -ge 2 ]] || usage; adrs="$2"; shift 2 ;;
            --frozen) [[ $# -ge 2 ]] || usage; frozen="$2"; shift 2 ;;
            -*) usage ;;
            *) [[ -z "$list" ]] || usage; list="$1"; shift ;;
        esac
    done
    [[ -n "$list" ]] || usage
    [[ -f "$list" ]] || { echo "triage-check: list not found: $list" >&2; exit 2; }
    [[ -z "$adrs" || -d "$adrs" ]] || { echo "triage-check: ADR directory not found: $adrs" >&2; exit 2; }
    [[ -z "$frozen" || -f "$frozen" ]] || { echo "triage-check: log not found: $frozen" >&2; exit 2; }

    check_rows "$list" "$adrs"
    if [[ -n "$adrs" ]]; then check_adrs "$adrs"; fi
    if [[ -n "$frozen" ]]; then check_frozen "$frozen"; fi
    [[ "$problems" -eq 0 ]]
}

main "$@"
