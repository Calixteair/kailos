#!/usr/bin/env bash
# Run shellcheck on the given files, or on every shell file of the repository
# (tracked or new, not ignored): *.sh, *.bash, *.bats, .githooks/* and the
# executable fixtures of tests/fixtures/ with a sh/bash shebang.
#
# Usage: tools/shellcheck.sh [file...]    repository files, or the given files
#        tools/shellcheck.sh --dir <dir>  every shell file under <dir> (not a git
#                                         checkout: the pre-commit index snapshot)
set -euo pipefail

# True when $1 is an executable file whose first line is a sh/bash shebang.
has_shell_shebang() {
    local first
    [[ -x "$1" ]] || return 1
    IFS= read -r first <"$1" || true
    [[ "$first" =~ ^#!.*(/|[[:space:]])(ba)?sh([[:space:]]|$) ]]
}

# Candidate paths, NUL-separated, relative to the current directory.
candidates_git() {
    git ls-files --cached --others --exclude-standard -z -- \
        '*.sh' '*.bash' '*.bats' '.githooks/*' 'tests/fixtures/*'
}

candidates_dir() {
    local f
    find . -type f \( -name '*.sh' -o -name '*.bash' -o -name '*.bats' \
        -o -path './.githooks/*' -o -path './tests/fixtures/*' \) -print0 |
        while IFS= read -r -d '' f; do printf '%s\0' "${f#./}"; done
}

# Keeps the shell files among the candidate paths read on stdin.
select_files() {
    local f
    while IFS= read -r -d '' f; do
        [[ -f "$f" ]] || continue
        [[ "$f" == *.kailos-precommit-*/* ]] && continue
        if [[ "$f" == tests/fixtures/* && "$f" != *.sh && "$f" != *.bash && "$f" != *.bats ]]; then
            has_shell_shebang "$f" || continue
        fi
        printf '%s\0' "$f"
    done
}

source_cmd=candidates_git
if [[ "${1:-}" == "--dir" ]]; then
    cd "${2:?usage: shellcheck.sh --dir <dir>}"
    source_cmd=candidates_dir
elif [[ $# -gt 0 ]]; then
    exec shellcheck -x --shell=bash -- "$@"
else
    cd "$(git rev-parse --show-toplevel)"
fi

mapfile -d '' files < <("$source_cmd" | select_files)
if [[ ${#files[@]} -eq 0 ]]; then
    echo "shellcheck: no shell file found"
    exit 0
fi
shellcheck -x --shell=bash -- "${files[@]}"
