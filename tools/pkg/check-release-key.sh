#!/usr/bin/env bash
# Check that the keyring of $GNUPGHOME holds an acceptable release signing key
# (ADR-0004): one certify-only primary key whose secret part is a stub, and
# exactly one signing-only subkey with a usable secret part that expires within
# a year. Expired or revoked subkeys without a secret part (the old ones, known
# from the public key) are ignored; a second usable one is refused, because the
# publication signs with the only one it finds.
#
# Usage: GNUPGHOME=<dir> check-release-key.sh [--expect <fingerprint>]
#   --expect  the primary key must have this fingerprint (the one in kailos-trusted)
#
# Exit codes: 0 acceptable (a warning on stderr when less than 30 days remain),
# 1 refused (one reason per line on stderr), 2 usage error or gpg failure.
#
# Colon fields (gnupg doc/DETAILS), 0-based after splitting on ':':
#   0 record type, 1 validity (e expired, r revoked), 4 key ID, 5 creation date,
#   6 expiration date (epoch seconds), 11 capabilities (on the primary key the
#   lowercase letters are its own, the uppercase ones summarise the whole key),
#   14 token serial number: '#' when the secret part is a stub, '+' when present.
set -euo pipefail

readonly MAX_LIFETIME=$((366 * 86400))
readonly WARN_BEFORE=$((30 * 86400))

reasons=()
now="$(date +%s)"
usable_subkeys=0
primaries=0
primary_fp=""

die() {
    echo "check-release-key: $*" >&2
    exit 2
}

refuse() {
    reasons+=("$*")
}

# The primary key must certify only, and its secret part must be absent.
check_primary() {
    local -a f=("$@")
    local caps="${f[11]:-}"
    caps="${caps//[^a-z]/}"
    primaries=$((primaries + 1))
    if [[ "$caps" != c ]]; then
        refuse "primary key ${f[4]} has capabilities '$caps', expected certify only ('c')"
    fi
    if [[ "${f[14]:-}" != '#' ]]; then
        refuse "primary secret key ${f[4]} is present, it must be a stub (offline primary key)"
    fi
}

# Checks an ssb record: refuses what cannot be the release signing key, counts
# the usable ones and warns when one ends soon.
check_subkey() {
    local -a f=("$@")
    local id="${f[4]}" caps="${f[11]:-}" created="${f[5]:-}" expires="${f[6]:-}" ok=1
    if [[ "${f[14]:-}" == '#' ]] && { [[ "${f[1]}" == [er] ]] || { [[ -n "$expires" ]] && ((expires <= now)); }; }; then
        return 0
    fi
    if [[ "$caps" != s ]]; then
        refuse "subkey $id has capabilities '$caps', expected signing only ('s')"
        ok=0
    fi
    if [[ "${f[1]}" == r ]]; then
        refuse "subkey $id is revoked"
        ok=0
    fi
    if [[ -z "$expires" ]]; then
        refuse "subkey $id has no expiry"
        ok=0
    elif ((expires <= now)) || [[ "${f[1]}" == e ]]; then
        refuse "subkey $id is expired"
        ok=0
    elif ((expires - created > MAX_LIFETIME)); then
        refuse "subkey $id is valid for more than 366 days after its creation"
        ok=0
    elif ((expires - now < WARN_BEFORE)); then
        echo "check-release-key: warning: subkey $id expires in $(((expires - now) / 86400)) days, rotate it" >&2
    fi
    if [[ "${f[14]:-}" == '#' ]]; then
        refuse "secret part of subkey $id is missing"
        ok=0
    fi
    if ((ok)) && [[ "$caps" == s ]]; then usable_subkeys=$((usable_subkeys + 1)); fi
}

# Reads the colon listing on stdin and applies the checks per record.
scan_records() {
    local -a f
    local kind=""
    while IFS=: read -ra f; do
        case "${f[0]:-}" in
            sec)
                kind=sec
                check_primary "${f[@]}"
                ;;
            ssb)
                kind=ssb
                check_subkey "${f[@]}"
                ;;
            fpr)
                if [[ "$kind" == sec && -z "$primary_fp" ]]; then primary_fp="${f[9]}"; fi
                ;;
        esac
    done
}

check_expected() {
    local want
    want="$(tr -d '[:space:]' <<<"$1" | tr '[:lower:]' '[:upper:]')"
    [[ "$want" =~ ^[0-9A-F]{40}$ ]] || die "--expect needs a 40-digit hexadecimal fingerprint"
    if [[ "$primary_fp" != "$want" ]]; then
        refuse "primary fingerprint ${primary_fp:-none} differs from the expected $want"
    fi
}

main() {
    local expect="" secret public_count
    while (($#)); do
        case "$1" in
            --expect)
                [[ $# -ge 2 ]] || die "--expect needs a fingerprint"
                expect="$2"
                shift 2
                ;;
            *) die "usage: GNUPGHOME=<dir> check-release-key.sh [--expect <fingerprint>]" ;;
        esac
    done
    [[ -n "${GNUPGHOME:-}" && -d "$GNUPGHOME" ]] || die "GNUPGHOME must name the keyring to check"
    command -v gpg >/dev/null 2>&1 || die "gpg not found"

    secret="$(gpg --batch --with-colons --list-secret-keys 2>/dev/null)" || die "gpg failed to read the secret keys"
    public_count="$(gpg --batch --with-colons --list-keys 2>/dev/null | grep -c '^pub:' || true)"
    scan_records <<<"$secret"

    if ((primaries != 1 || public_count != 1)); then
        refuse "found $primaries secret and $public_count public primary keys, expected exactly one of each"
    fi
    if ((usable_subkeys == 0)); then
        refuse "no usable signing subkey"
    elif ((usable_subkeys > 1)); then
        refuse "$usable_subkeys usable signing subkeys, expected exactly one: export only the new one (see docs/process/release-key.md)"
    fi
    if [[ -n "$expect" ]]; then check_expected "$expect"; fi

    if ((${#reasons[@]})); then
        printf 'check-release-key: %s\n' "${reasons[@]}" >&2
        exit 1
    fi
    echo "check-release-key: ok (primary $primary_fp)"
}

main "$@"
