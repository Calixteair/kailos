#!/usr/bin/env bash
# Parse every mermaid block of every *.md under a directory (default
# docs/architecture) with the official mermaid-cli container image, the same
# grammar GitHub renders. Reports `file.md:LINE: mermaid parse error` plus the
# tool's message, or `file.md:LINE: unclosed mermaid block`, and exits 1 on any
# failure.
#
# Usage: check-mermaid.sh [--no-render] [DIR]
#   --no-render  only check the fences (no podman needed, runs anywhere).
#
# Rendering runs on the host with podman, NOT inside kailos-dev (no
# podman-in-podman).
#
# Permissions under rootless podman: the image runs as an unprivileged user
# (uid 1000) that maps to a sub-uid, not to the host user. So the temp dir is
# made world-readable and mounted read-only, and the output goes to a tmpfs
# that the image user can write to (no --userns=keep-id, no host write access).
set -euo pipefail

# Pinned by the multi-arch index digest (amd64 + arm64) of tag 12.0.1.
readonly IMAGE="docker.io/minlag/mermaid-cli:12.0.1@sha256:18938e53497376d524e04b1fc0bf7b6d61a491ce9ff7032bb2855d57155acb10"

die() { echo "check-mermaid: $*" >&2; exit 2; }

# Fail early unless the container runtime is usable on this host.
require_runtime() {
    [[ "${KAILOS_DEV_CONTAINER:-}" != 1 ]] \
        || die "run 'just mermaid' on the host: it needs podman and the mermaid-cli image, not kailos-dev"
    command -v podman >/dev/null 2>&1 || die "podman not found; install it first"
}

# Fence-aware scan of one Markdown file ($1, file id $2). Any fence (3+ ` or ~,
# up to 3 spaces of indent) is tracked so a mermaid example nested in a longer
# fence is not parsed. Blocks are written to $tmp/ID-N.mmd; prints "ID-N<TAB>LINE"
# per closed block and "UNCLOSED<TAB>LINE" for a block never closed.
extract_blocks() {
    awk -v out="$tmp" -v base="$2" '
    function parse(s,   n) {
        match(s, /^ */)
        if (RLENGTH > 3) { fch = ""; return 0 }
        s = substr(s, RLENGTH + 1); fch = substr(s, 1, 1)
        if (fch != "`" && fch != "~") return 0
        n = 0
        while (substr(s, n + 1, 1) == fch) n++
        finfo = substr(s, n + 1)
        return n
    }
    {
        n = parse($0)
        if (open) {
            if (n >= flen && fch == fchar && finfo ~ /^[ \t]*$/) {
                if (mm) { close(name); printf "%s-%d\t%d\n", base, count, start }
                open = 0
            } else if (mm) print > name
            next
        }
        if (n < 3 || (fch == "`" && index(finfo, "`"))) next
        open = 1; fchar = fch; flen = n
        mm = (finfo ~ /^[ \t]*mermaid[ \t]*$/)
        if (mm) { count++; start = NR; name = out "/" base "-" count ".mmd"; printf "" > name }
    }
    END { if (open && mm) { close(name); printf "UNCLOSED\t%d\n", start } }' "$1"
}

# Render one block; print the tool message on failure.
render_block() {
    local id="$1" log
    require_runtime
    chmod 644 "$tmp/$id.mmd"
    if log="$(podman run --rm --volume "$tmp:/data:ro" --tmpfs /out:rw,mode=1777 \
        "$IMAGE" -i "/data/$id.mmd" -o "/out/$id.svg" 2>&1)"; then
        return 0
    fi
    grep -A4 -m1 'Error' <<<"$log" || tail -n 5 <<<"$log"
    return 1
}

# Path shown to the user: relative to the repository root when possible.
display_path() {
    local p="${1#./}"
    if [[ -n "$root" && "$p" == "$root"/* ]]; then p="${p#"$root"/}"; fi
    printf '%s' "$p"
}

# Check every block of one file; return 1 if any is unclosed or fails to parse.
check_file() {
    local file="$1" id="$2" shown line block status=0
    shown="$(display_path "$file")"
    while IFS=$'\t' read -r block line; do
        [[ -n "$block" ]] || continue
        if [[ "$block" == UNCLOSED ]]; then
            echo "$shown:$line: unclosed mermaid block"
            status=1
        elif [[ "$render" == 1 ]]; then
            if ! render_block "$block" >"$tmp/$block.log"; then
                echo "$shown:$line: mermaid parse error"
                sed 's/^/    /' "$tmp/$block.log"
                status=1
            fi
        fi
    done < <(extract_blocks "$file" "$id")
    return "$status"
}

main() {
    local file count=0 status=0
    while IFS= read -r -d '' file; do
        check_file "$file" "f$count" || status=1
        count=$((count + 1))
    done < <(find "$dir" -name '*.md' -type f -print0 | sort -z)
    return "$status"
}

render=1
if [[ "${1:-}" == --no-render ]]; then render=0; shift; fi
dir="${1:-docs/architecture}"
[[ -d "$dir" ]] || die "no such directory: $dir"
root="$(git rev-parse --show-toplevel 2>/dev/null || true)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
chmod 755 "$tmp"
main
