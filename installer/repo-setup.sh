#!/usr/bin/env bash
# Add the signed [kailos] pacman repository to the system.
#
# Usage: repo-setup.sh [--server URL] [--root DIR]
#
#   --server URL  repository URL (default: the GitHub release `repo`)
#   --root DIR    treat DIR as the filesystem root (tests only); the Include
#                 line written to pacman.conf still names /etc/pacman.d/kailos.conf
#
# Writes /etc/pacman.d/kailos.conf (SigLevel = Required TrustedOnly, not
# configurable, whatever the global SigLevel is) and appends one `Include` line
# to /etc/pacman.conf, nothing else. Idempotent.
#
# Refuses, before writing anything, when a [kailos] repository is already
# defined elsewhere or an Include pattern of pacman.conf already covers
# /etc/pacman.d/kailos.conf (it would be registered twice). After writing it
# asks pacman-conf for the effective repository (one `kailos`, the expected
# Server and SigLevel) and restores both files when it differs. The check of
# Include patterns only reads pacman.conf itself; a pattern hidden in an
# included file is caught by the effective check after writing.
# Silent on success; errors are `repo-setup: <file>: <reason>` on stderr
# (user-facing text moves to Fluent with the installer, lot 3).
# Uses sudo only for the writes below when not root.
set -euo pipefail

default_server="https://github.com/Calixteair/kailos/releases/download/repo"
include_path="/etc/pacman.d/kailos.conf"
include_line="Include = $include_path"
include_regex="^[[:space:]]*Include[[:space:]]*=[[:space:]]*${include_path//./\\.}[[:space:]]*\$"
expected_siglevel="PackageRequired PackageTrustedOnly DatabaseRequired DatabaseTrustedOnly"

scratch=""
pc_conf=""
tmpfiles=()
dirty=0
root="" conf="" repo_conf="" server=""

die() { echo "repo-setup: $1: $2" >&2; exit 1; }

# Run the given command as root (through sudo when needed).
as_root() {
    if [[ "$(id -u)" == 0 ]]; then "$@"; else sudo -- "$@"; fi
}

# A server is one URL: a scheme, then printable characters only (no space, no
# newline), and no `$` (pacman would expand it and the result could not be checked).
validate_server() {
    local url="$1"
    [[ "$url" =~ ^[A-Za-z][A-Za-z0-9+.-]*://[[:graph:]]+$ && "$url" != *'$'* ]] \
        || die "--server" "not a URL without whitespace, control characters or \$"
}

# pacman-conf on the target configuration (under --root when given), or on the
# file pc_conf when set (a copy whose Include paths already name --root).
pc() {
    if [[ -n "$pc_conf" ]]; then
        pacman-conf --config "$pc_conf" "$@"
    elif [[ -n "$root" ]]; then
        pacman-conf --config /etc/pacman.conf --sysroot "$root" "$@"
    else
        pacman-conf --config /etc/pacman.conf "$@"
    fi
}

# Replace file $2 by the content of file $1 in one rename, as root. The
# temporary file comes from mktemp (random name, created exclusively) in the
# directory of $2, so a planted link is never followed. Mode and ownership are
# those of file $3 when given, else root:root 0644.
replace_file() {
    local src="$1" dest="$2" ref="${3:-}" tmp
    tmp="$(as_root mktemp -- "$dest.XXXXXX")" || die "$dest" "cannot create a temporary file"
    tmpfiles+=("$tmp")
    as_root tee -- "$tmp" <"$src" >/dev/null
    if [[ -n "$ref" ]]; then
        as_root chmod --reference="$ref" -- "$tmp"
        as_root chown --reference="$ref" -- "$tmp"
    else
        as_root chmod 0644 -- "$tmp"
        as_root chown root:root -- "$tmp"
    fi
    as_root mv -f -- "$tmp" "$dest"
}

# Number of lines of pacman.conf that include the repository file.
include_count() { grep -Ec "$include_regex" "$conf" || true; }

# Number of repositories named kailos in the configuration read by pc.
repo_count() {
    local list
    list="$(pc --repo-list)" || die "$conf" "pacman-conf cannot read the configuration"
    grep -cx kailos <<<"$list" || true
}

# True when an Include pattern of pacman.conf other than ours matches our file
# (a glob star never crosses a slash, hence the depth comparison).
covered_by_other_include() {
    local line pattern
    while IFS= read -r line; do
        pattern="${line#*=}"
        pattern="${pattern#"${pattern%%[![:space:]]*}"}"
        pattern="${pattern%"${pattern##*[![:space:]]}"}"
        [[ "$pattern" == "$include_path" ]] && continue
        [[ "${pattern//[^\/]/}" == "${include_path//[^\/]/}" ]] || continue
        # shellcheck disable=SC2053  # the pattern is meant to be a glob
        [[ "$include_path" == $pattern ]] && return 0
    done < <(grep -E '^[[:space:]]*Include[[:space:]]*=' "$conf" || true)
    return 1
}

# Refuse, before any write, a configuration that would register kailos twice
# or that defines it outside our file. pacman-conf reads a copy of pacman.conf
# without our own Include lines, which must then not define kailos at all
# (our file may not exist yet).
check_registration() {
    local has
    has="$(include_count)"
    [[ "$has" -le 1 ]] || die "$conf" "$include_path is included $has times"
    covered_by_other_include \
        && die "$conf" "an Include pattern already covers $include_path (repository registered twice)"
    grep -Ev "$include_regex" "$conf" | sed -E "s|^([[:space:]]*Include[[:space:]]*=[[:space:]]*)/|\\1$root/|" \
        >"$scratch/others.conf" || true
    pc_conf="$scratch/others.conf"
    [[ "$(repo_count)" -eq 0 ]] \
        || die "$conf" "a [kailos] repository is already defined outside $include_path"
    pc_conf=""
    [[ ! -L "$repo_conf" ]] || die "$repo_conf" "is a symbolic link"
}

# Keep a copy of both files to restore them on failure.
backup_files() {
    cp -p -- "$conf" "$scratch/conf.orig"
    if [[ -f "$repo_conf" ]]; then cp -p -- "$repo_conf" "$scratch/repo.orig"; fi
}

# Put both files back as backup_files saw them (best effort, on the way out).
rollback() {
    replace_file "$scratch/conf.orig" "$conf" "$conf" || true
    if [[ -f "$scratch/repo.orig" ]]; then
        replace_file "$scratch/repo.orig" "$repo_conf" || true
    else
        as_root rm -f -- "$repo_conf" || true
    fi
    echo "repo-setup: $conf: changes rolled back" >&2
}

cleanup() {
    local status=$?
    if [[ "$dirty" == 1 ]]; then rollback; fi
    local f
    for f in "${tmpfiles[@]}"; do as_root rm -f -- "$f" 2>/dev/null || true; done
    if [[ -n "$scratch" ]]; then rm -rf "$scratch"; fi
    exit "$status"
}

# Write the repository definition file when it differs from what is there.
write_repo_conf() {
    local tmp="$scratch/kailos.conf"
    printf '[kailos]\nSigLevel = Required TrustedOnly\nServer = %s\n' "$server" >"$tmp"
    if [[ -f "$repo_conf" && "$(<"$repo_conf")" == "$(<"$tmp")" ]]; then
        return 0
    fi
    dirty=1
    as_root mkdir -p "$(dirname "$repo_conf")"
    replace_file "$tmp" "$repo_conf"
}

# Append the Include line to pacman.conf unless it is already there; the
# replacement keeps mode and ownership.
add_include() {
    local next="$scratch/pacman.conf"
    if [[ "$(include_count)" -ge 1 ]]; then
        return 0
    fi
    cp -- "$conf" "$next"
    if [[ -s "$conf" && -n "$(tail -c1 "$conf")" ]]; then echo >>"$next"; fi
    echo "$include_line" >>"$next"
    dirty=1
    replace_file "$next" "$conf" "$conf"
}

# The effective repository must be exactly ours.
verify_registration() {
    local sig want="$server"
    # pacman-conf prefixes local paths with the system root
    if [[ -n "$root" && "$server" == file://* ]]; then want="file://$root${server#file://}"; fi
    [[ "$(repo_count)" == 1 ]] || return 1
    [[ "$(pc --repo kailos Server)" == "$want" ]] || return 1
    sig="$(pc --repo kailos SigLevel | tr '\n' ' ')"
    [[ "$sig" == "$expected_siglevel " ]]
}

parse_args() {
    while [[ $# -gt 0 ]]; do
        case "$1" in
            --server) [[ $# -ge 2 ]] || die "--server" "missing value"; server="$2"; shift 2 ;;
            --root) [[ $# -ge 2 ]] || die "--root" "missing value"; root="${2%/}"; shift 2 ;;
            *) die "$1" "unknown option" ;;
        esac
    done
}

main() {
    server="$default_server"
    parse_args "$@"
    validate_server "$server"
    if [[ -n "$root" && ! -d "$root" ]]; then die "$root" "not a directory"; fi
    conf="$(readlink -f -- "$root/etc/pacman.conf")"
    [[ -f "$conf" ]] || die "$root/etc/pacman.conf" "not found"
    repo_conf="$root$include_path"
    scratch="$(mktemp -d)"
    trap cleanup EXIT
    check_registration
    backup_files
    write_repo_conf
    add_include
    verify_registration \
        || die "$conf" "the effective [kailos] repository is not the expected one"
    dirty=0
}

main "$@"
