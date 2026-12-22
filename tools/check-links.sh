#!/usr/bin/env bash
# Check the relative links of every git-tracked Markdown file under a directory
# (default: repository root). Reports `file:LINE: broken link: target (reason)`
# and exits 1 if any link does not resolve to something GitHub would serve: the
# target must exist, be tracked by git (a directory needs one tracked file) and
# stay inside the scanned directory. A leading `/` is relative to that directory.
#
# Handled: inline links and images `[t](target "title")`, `[t](<target>)`
# (balanced parentheses allowed), reference definitions `[id]: target`, and the
# `href` of `<a>` / `src` of `<img>` (same line). Ignored: URLs with a scheme,
# `//host` links, pure `#anchor`, footnote definitions, fenced code blocks
# (any length, ` or ~, nested), inline code spans, HTML comments.
set -euo pipefail

# awk helpers (mawk and gawk compatible).
# shellcheck disable=SC2016 # awk code, no shell expansion wanted
readonly AWK_LIB='
function emit(s,   t, i, c, d, n) {
    sub(/^[ \t]+/, "", s)
    t = ""
    if (substr(s, 1, 1) == "<") { t = substr(s, 2); sub(/>.*/, "", t) }
    else {
        d = 0; n = length(s)
        for (i = 1; i <= n; i++) {
            c = substr(s, i, 1)
            if (c == " " || c == "\t") break
            if (c == "(") d++
            else if (c == ")") { if (d == 0) break; d-- }
            t = t c
        }
    }
    if (t != "") printf "%d\t%s\n", NR, t
}
function strip_comments(s,   out, i, j) {
    out = ""
    while (1) {
        if (incomment) {
            j = index(s, "-->")
            if (!j) return out
            s = substr(s, j + 3); incomment = 0
        } else {
            i = index(s, "<!--")
            if (!i) return out s
            out = out substr(s, 1, i - 1); s = substr(s, i + 4); incomment = 1
        }
    }
}
function fence_run(s,   n) {
    match(s, /^ */)
    if (RLENGTH > 3) { fch = ""; return 0 }
    s = substr(s, RLENGTH + 1); fch = substr(s, 1, 1)
    if (fch != "`" && fch != "~") return 0
    n = 0
    while (substr(s, n + 1, 1) == fch) n++
    frest = substr(s, n + 1)
    return n
}
function html_attrs(s,   v, q, i) {
    while (match(tolower(s), "<(a|img)[ \t]([^>]*[ \t])?(href|src)=[\"\047]")) {
        q = substr(s, RSTART + RLENGTH - 1, 1)
        s = substr(s, RSTART + RLENGTH)
        i = index(s, q)
        v = (i ? substr(s, 1, i - 1) : s)
        s = (i ? substr(s, i + 1) : "")
        if (v != "") printf "%d\t%s\n", NR, v
    }
}'

# shellcheck disable=SC2016 # awk code, no shell expansion wanted
readonly AWK_MAIN='
{
    line = $0
    if (fence) {
        n = fence_run(line)
        if (n >= flen && fch == fchar && frest ~ /^[ \t]*$/) fence = 0
        next
    }
    line = strip_comments(line)
    n = fence_run(line)
    if (n >= 3 && !(fch == "`" && index(frest, "`"))) { fence = 1; fchar = fch; flen = n; next }
    gsub(/`[^`]*`/, "", line)
    if (line ~ /^ *\[\^[^]]+\]:/) sub(/^ *\[\^[^]]+\]:/, "", line)
    else if (match(line, /^ *\[[^]]+\]:/)) emit(substr(line, RLENGTH + 1))
    rest = line
    while (match(rest, /\]\(/)) { rest = substr(rest, RSTART + RLENGTH); emit(rest) }
    html_attrs(line)
}'

# Print "LINE<TAB>target" for each link candidate of one Markdown file.
extract_links() {
    awk "$AWK_LIB $AWK_MAIN" "$1"
}

url_decode() {
    printf '%b' "${1//%/\\x}"
}

# Succeed when the link target is checkable (relative path, not a URL/anchor).
is_local() {
    [[ -n "$1" && "$1" != '#'* && "$1" != //* && ! "$1" =~ ^[A-Za-z][A-Za-z0-9+.-]*: ]]
}

# Lexically normalise a relative path ($1); fail if it climbs above the root.
normalize() {
    local -a parts out=()
    local part IFS=/
    read -ra parts <<<"$1"
    for part in "${parts[@]}"; do
        case "$part" in
            '' | .) ;;
            ..) ((${#out[@]})) || return 1; unset 'out[${#out[@]}-1]' ;;
            *) out+=("$part") ;;
        esac
    done
    if ((${#out[@]})); then printf '%s' "${out[*]}"; else printf '.'; fi
}

# Validate the decoded path $2 of a link found in directory $1. On failure
# print the reason and return 1.
resolve_link() {
    local base="$1" path="$2" joined resolved
    if [[ "$path" == /* ]]; then joined="${path#/}"; else joined="$base/$path"; fi
    if ! resolved="$(normalize "$joined")"; then echo "outside repository"; return 1; fi
    if [[ ! -e "$resolved" ]]; then echo "missing"; return 1; fi
    if ! git --literal-pathspecs ls-files --error-unmatch -- "$resolved" >/dev/null 2>&1; then
        echo "not tracked"
        return 1
    fi
}

check_file() {
    local file="$1" line target path base reason links broken=0
    base="$(dirname "$file")"
    links="$(extract_links "$file")"
    while IFS=$'\t' read -r line target; do
        is_local "$target" || continue
        path="${target%%#*}"
        path="${path%%\?*}"
        [[ -n "$path" ]] || continue
        if ! reason="$(resolve_link "$base" "$(url_decode "$path")")"; then
            echo "$file:$line: broken link: $target ($reason)"
            broken=1
        fi
    done <<<"$links"
    return "$broken"
}

main() {
    local dir="${1:-}" file status=0
    if [[ -z "$dir" ]]; then dir="$(git rev-parse --show-toplevel)"; fi
    cd "$dir"
    while IFS= read -r -d '' file; do
        [[ -f "$file" ]] || continue
        check_file "$file" || status=1
    done < <(git ls-files -z -- '*.md')
    return "$status"
}

main "$@"
