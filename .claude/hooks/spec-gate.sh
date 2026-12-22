#!/usr/bin/env bash
# Claude Code PreToolUse hook (Edit|Write|NotebookEdit): while the branch is
# named <type>/NNNN-<slug> and SPEC-NNNN is not approved, refuse edits outside
# specs/ and docs/ (SPEC-0002 AC-17); allow everything else (AC-18).
# Contract: hook JSON on stdin; exit 0 allows, exit 2 blocks and shows stderr
# to the agent. Any unexpected input allows: never lock the user out.
set -euo pipefail

warn() { printf 'spec-gate: warning: %s\n' "$1" >&2; }

if ! command -v jq >/dev/null 2>&1; then
    warn "jq not found, spec gate skipped (CI still enforces it)"
    exit 0
fi

input="$(cat)"
if ! target="$(jq -er '.tool_input | (.file_path // .notebook_path // empty)' <<<"$input" 2>/dev/null)" \
    || [[ -z "$target" ]]; then
    warn "no file path in the hook input, spec gate skipped"
    exit 0
fi
cwd="$(jq -r '.cwd // empty' <<<"$input" 2>/dev/null || true)"
[[ -n "$cwd" ]] || cwd="$PWD"

# Common git dir of the repository containing directory $1 (empty if none).
common_dir() {
    git -C "$1" rev-parse --path-format=absolute --git-common-dir 2>/dev/null || true
}

# Nearest existing ancestor directory of path $1.
existing_dir() {
    local d="$1"
    while [[ ! -d "$d" ]]; do d="$(dirname "$d")"; done
    printf '%s\n' "$d"
}

# status: of the first front-matter block of spec file $1, comment stripped.
spec_status() {
    awk '
        { sub(/\r$/, "") }
        NR == 1 && $0 != "---" { exit }
        NR > 1 && $0 == "---" { exit }
        /^status:/ {
            sub(/^status:[ \t]*/, ""); sub(/[ \t]*#.*$/, ""); sub(/[ \t]+$/, "")
            print; exit
        }' "$1"
}

project="${CLAUDE_PROJECT_DIR:-$cwd}"
project_common="$(common_dir "$project")"
[[ -n "$project_common" ]] || exit 0

[[ "$target" == /* ]] || target="$cwd/$target"
target="$(realpath -m -- "$target")"
target_dir="$(existing_dir "$(dirname "$target")")"
[[ "$(common_dir "$target_dir")" == "$project_common" ]] || exit 0

root="$(git -C "$target_dir" rev-parse --show-toplevel 2>/dev/null)" || exit 0
root="$(realpath -- "$root")"
rel="${target#"$root"/}"
[[ "$rel" != "$target" ]] || exit 0

branch="$(git -C "$root" symbolic-ref --short -q HEAD || true)"
re='^([^/]+/)+([0-9]{4})[-_].+$'
[[ "$branch" =~ $re ]] || exit 0
number="${BASH_REMATCH[2]}"

case "$rel" in specs/* | docs/*) exit 0 ;; esac

spec=""
found=0
for candidate in "$root"/specs/"$number"-*/spec.md; do
    [[ -f "$candidate" ]] || continue
    spec="$candidate"
    found=$((found + 1))
done
status=""
[[ "$found" -ne 1 ]] || status="$(spec_status "$spec")"
case "$status" in approved | planned | implemented) exit 0 ;; esac

{
    printf 'spec-gate: edit refused on branch %s: ' "$branch"
    if [[ -z "$spec" ]]; then
        printf 'no spec found at specs/%s-*/spec.md.\n' "$number"
    elif [[ "$found" -gt 1 ]]; then
        printf 'several specs carry the number %s; keep one.\n' "$number"
    else
        printf 'SPEC-%s (%s) has status "%s", not approved.\n' \
            "$number" "${spec#"$root"/}" "${status:-unknown}"
    fi
    printf 'Only specs/ and docs/ can be edited until gate 1 (spec approval) passes: '
    printf 'ask the maintainer to approve the spec, or limit this edit to specs/ and docs/.\n'
} >&2
exit 2
