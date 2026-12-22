#!/usr/bin/env bats
# SPEC-0003 AC-9, AC-10: tools/pkg/check-release-key.sh accepts the key of the
# documented procedure and refuses everything else. Every key is generated at
# runtime in a temporary GNUPGHOME (never the user's), ed25519, no passphrase.

setup() {
    load ../test_helper
    check="$REPO_ROOT/tools/pkg/check-release-key.sh"
    homes=()
    offline="" ci=""
}

teardown() {
    local h
    for h in "${homes[@]}"; do
        GNUPGHOME="$h" gpgconf --kill all 2>/dev/null || true
        rm -rf "$h"
    done
}

# Create an empty keyring in a short path (gpg-agent sockets live there) and
# store its path in the variable named $1 (no subshell: teardown must know it).
new_home() {
    local -n out="$1"
    out="$(mktemp -d /tmp/kgpg.XXXXXX)"
    chmod 700 "$out"
    homes+=("$out")
}

# gpg in keyring $1, batch mode, no passphrase.
g() {
    local home="$1"
    shift
    GNUPGHOME="$home" gpg --batch --quiet --pinentry-mode loopback --passphrase '' "$@" 2>/dev/null
}

# Fingerprint of the first key of keyring $1.
fingerprint() {
    GNUPGHOME="$1" gpg --batch --with-colons --list-keys 2>/dev/null | awk -F: '/^fpr/{print $10; exit}'
}

# Timestamp "$1 days ago" in the format of --faked-system-time.
days_ago() {
    date -u -d "$1 days ago" +%Y%m%dT%H%M%S
}

# The documented procedure: certify-only primary, then a signing subkey.
# make_offline <home> [<subkey-usage> <subkey-validity> [<age in days> [<algo>]]]
make_offline() {
    local home="$1" usage="${2:-sign}" validity="${3:-1y}" age="${4:-0}" algo="${5:-ed25519}" fp
    local -a clock=()
    if ((age > 0)); then clock=(--faked-system-time "$(days_ago "$age")"); fi
    g "$home" "${clock[@]}" --quick-generate-key "kailOS release signing" ed25519 cert never
    fp="$(fingerprint "$home")"
    g "$home" "${clock[@]}" --quick-add-key "$fp" "$algo" "$usage" "$validity"
}

# What goes to CI: the secret subkeys of keyring $1, imported into a new
# keyring whose path is stored in the variable named $2.
make_ci() {
    local -n target="$2"
    new_home target
    GNUPGHOME="$1" gpg --batch --export-secret-subkeys 2>/dev/null |
        GNUPGHOME="$target" gpg --batch --quiet --import 2>/dev/null
}

# Fingerprints of the subkeys of keyring $1, in creation order.
subkeys() {
    GNUPGHOME="$1" gpg --batch --with-colons --list-keys 2>/dev/null |
        awk -F: '/^sub:/ { s = 1; next } s && /^fpr:/ { print $10; s = 0 }'
}

# Rotation, as documented: a second signing subkey on the offline keyring $1.
add_subkey() {
    g "$1" --quick-add-key "$(fingerprint "$1")" ed25519 sign 1y
}

# The CI keyring as $ci: the public key of keyring $1 (it knows every subkey, as
# the one of a user does) and the secret part of the subkey $2 only.
make_ci_with_public() {
    new_home ci
    GNUPGHOME="$1" gpg --batch --export 2>/dev/null | GNUPGHOME="$ci" gpg --batch --quiet --import 2>/dev/null
    GNUPGHOME="$1" gpg --batch --export-secret-subkeys "$2!" 2>/dev/null |
        GNUPGHOME="$ci" gpg --batch --quiet --import 2>/dev/null
}

# Offline keyring and CI keyring as $offline and $ci.
good_pair() {
    new_home offline
    make_offline "$offline" "$@"
    make_ci "$offline" ci
}

# verifies: SPEC-0003/AC-9, SPEC-0003/AC-10
@test "accepts the result of the documented procedure" {
    good_pair
    GNUPGHOME="$ci" run "$check"
    assert_success
    assert_output --partial "ok (primary $(fingerprint "$offline"))"
}

# verifies: SPEC-0003/AC-9
@test "accepts the expected fingerprint, in lower case with spaces" {
    good_pair
    local fp
    fp="$(fingerprint "$offline" | tr 'A-F' 'a-f' | sed 's/..../& /g')"
    GNUPGHOME="$ci" run "$check" --expect "$fp"
    assert_success
}

# verifies: SPEC-0003/AC-9
@test "refuses another fingerprint" {
    good_pair
    GNUPGHOME="$ci" run "$check" --expect "$(printf 'AB%.0s' {1..20})"
    assert_failure 1
    assert_output --partial "differs from the expected"
}

# verifies: SPEC-0003/AC-9
@test "refuses a malformed fingerprint as a usage error" {
    good_pair
    GNUPGHOME="$ci" run "$check" --expect "1234"
    assert_failure 2
}

# verifies: SPEC-0003/AC-10
@test "refuses a primary secret key that is present" {
    good_pair
    GNUPGHOME="$offline" run "$check"
    assert_failure 1
    assert_output --partial "primary secret key"
    assert_output --partial "must be a stub"
}

# verifies: SPEC-0003/AC-9
@test "refuses a subkey valid for two years" {
    good_pair sign 2y
    GNUPGHOME="$ci" run "$check"
    assert_failure 1
    assert_output --partial "more than 366 days"
}

# verifies: SPEC-0003/AC-9
@test "refuses a subkey without expiry" {
    good_pair sign never
    GNUPGHOME="$ci" run "$check"
    assert_failure 1
    assert_output --partial "has no expiry"
}

# verifies: SPEC-0003/AC-9
@test "refuses an expired subkey" {
    good_pair sign 1y 400
    GNUPGHOME="$ci" run "$check"
    assert_failure 1
    assert_output --partial "is expired"
    assert_output --partial "no usable signing subkey"
}

# verifies: SPEC-0003/AC-9
@test "refuses a revoked subkey" {
    new_home offline
    make_offline "$offline"
    printf 'key 1\nrevkey\ny\n0\n\ny\nsave\n' |
        GNUPGHOME="$offline" gpg --batch --quiet --pinentry-mode loopback --passphrase '' \
            --command-fd 0 --edit-key "$(fingerprint "$offline")" >/dev/null 2>&1
    make_ci "$offline" ci
    GNUPGHOME="$ci" run "$check"
    assert_failure 1
    assert_output --partial "is revoked"
}

# verifies: SPEC-0003/AC-9
@test "refuses a keyring without signing subkey" {
    good_pair encr 1y 0 cv25519
    GNUPGHOME="$ci" run "$check"
    assert_failure 1
    assert_output --partial "expected signing only"
    assert_output --partial "no usable signing subkey"
}

# verifies: SPEC-0003/AC-9
@test "refuses a subkey that can do more than sign" {
    good_pair sign,auth 1y
    GNUPGHOME="$ci" run "$check"
    assert_failure 1
    assert_output --partial "expected signing only"
}

# verifies: SPEC-0003/AC-9
@test "refuses a primary key that can sign" {
    new_home offline
    g "$offline" --quick-generate-key "kailOS release signing" ed25519 cert,sign never
    g "$offline" --quick-add-key "$(fingerprint "$offline")" ed25519 sign 1y
    make_ci "$offline" ci
    GNUPGHOME="$ci" run "$check"
    assert_failure 1
    assert_output --partial "expected certify only"
}

# verifies: SPEC-0003/AC-9
@test "refuses a keyring with two primary keys" {
    good_pair
    local other
    new_home other
    make_offline "$other"
    GNUPGHOME="$other" gpg --batch --export-secret-subkeys 2>/dev/null |
        GNUPGHOME="$ci" gpg --batch --quiet --import 2>/dev/null
    GNUPGHOME="$ci" run "$check"
    assert_failure 1
    assert_output --partial "expected exactly one"
}

# verifies: SPEC-0003/AC-9
@test "refuses an empty keyring" {
    new_home ci
    GNUPGHOME="$ci" run "$check"
    assert_failure 1
    assert_output --partial "no usable signing subkey"
}

# verifies: SPEC-0003/AC-9
@test "warns, and still accepts, when less than 30 days remain" {
    good_pair sign 1y 340
    GNUPGHOME="$ci" run "$check"
    assert_success
    assert_output --partial "warning: subkey"
    assert_output --partial "rotate it"
}

# verifies: SPEC-0003/AC-9
@test "does not warn with more than 30 days left" {
    good_pair sign 1y 300
    GNUPGHOME="$ci" run "$check"
    assert_success
    refute_output --partial "warning"
}

# verifies: SPEC-0003/AC-9
@test "refuses to run without a GNUPGHOME of its own" {
    unset GNUPGHOME
    run "$check"
    assert_failure 2
}

# verifies: SPEC-0003/AC-9
@test "refuses two usable signing subkeys: the publication would sign with the oldest" {
    new_home offline
    make_offline "$offline"
    add_subkey "$offline"
    make_ci "$offline" ci
    GNUPGHOME="$ci" run "$check"
    assert_failure 1
    assert_output --partial "2 usable signing subkeys, expected exactly one"
}

# verifies: SPEC-0003/AC-9
@test "accepts the new subkey alone, exported with its fingerprint and an exclamation mark" {
    new_home offline
    make_offline "$offline"
    add_subkey "$offline"
    local new
    new="$(subkeys "$offline" | tail -n 1)"
    new_home ci
    GNUPGHOME="$offline" gpg --batch --export-secret-subkeys "$new!" 2>/dev/null |
        GNUPGHOME="$ci" gpg --batch --quiet --import 2>/dev/null
    GNUPGHOME="$ci" run "$check"
    assert_success
}

# verifies: SPEC-0003/AC-9
@test "ignores an expired subkey without secret part next to the usable one" {
    new_home offline
    make_offline "$offline" sign 1y 400
    add_subkey "$offline"
    make_ci_with_public "$offline" "$(subkeys "$offline" | tail -n 1)"
    GNUPGHOME="$ci" run "$check"
    assert_success
}

# verifies: SPEC-0003/AC-9
@test "ignores a revoked subkey without secret part next to the usable one" {
    new_home offline
    make_offline "$offline"
    add_subkey "$offline"
    printf 'key 1\nrevkey\ny\n0\n\ny\nsave\n' |
        GNUPGHOME="$offline" gpg --batch --quiet --pinentry-mode loopback --passphrase '' \
            --command-fd 0 --edit-key "$(fingerprint "$offline")" >/dev/null 2>&1
    make_ci_with_public "$offline" "$(subkeys "$offline" | tail -n 1)"
    GNUPGHOME="$ci" run "$check"
    assert_success
}

# verifies: SPEC-0003/AC-9
@test "refuses a valid subkey whose secret part is missing" {
    new_home offline
    make_offline "$offline"
    add_subkey "$offline"
    make_ci_with_public "$offline" "$(subkeys "$offline" | tail -n 1)"
    GNUPGHOME="$ci" run "$check"
    assert_failure 1
    assert_output --partial "secret part of subkey"
    assert_output --partial "is missing"
    refute_output --partial "ok (primary"
}

# verifies: SPEC-0003/AC-9
@test "refuses a keyring that knows a second public primary key" {
    good_pair
    local other
    new_home other
    make_offline "$other"
    GNUPGHOME="$other" gpg --batch --export 2>/dev/null | GNUPGHOME="$ci" gpg --batch --quiet --import 2>/dev/null
    GNUPGHOME="$ci" run "$check"
    assert_failure 1
    assert_output --partial "found 1 secret and 2 public primary keys"
}
