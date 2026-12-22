#!/usr/bin/env bats
# SPEC-0003 AC-11: kailos-keyring ships the release primary public key.
# Skipped while the maintainer has not added the real key (offline ceremony,
# docs/process/release-key.md). Runs only in the test container.

setup() {
    load helper
    dir="$PACKAGING/kailos-keyring"
    if [[ ! -f "$dir/kailos.gpg" ]]; then
        skip "packaging/kailos-keyring/kailos.gpg is absent: the release key does not exist yet"
    fi
}

# verifies: SPEC-0003/AC-11
@test "kailos-trusted names the primary key of kailos.gpg" {
    local fpr
    fpr="$(primary_fingerprint "$dir/kailos.gpg")"
    [ -n "$fpr" ]
    run cat "$dir/kailos-trusted"
    assert_output "$fpr:4:"
}

# verifies: SPEC-0003/AC-11
@test "the primary key only certifies and a signing subkey with an expiry exists" {
    local colons pub_caps sub_caps sub_expiry
    colons="$(gpg --batch --show-keys --with-colons "$dir/kailos.gpg")"
    pub_caps="$(awk -F: '$1 == "pub" { print $12; exit }' <<<"$colons")"
    sub_caps="$(awk -F: '$1 == "sub" { print $12; exit }' <<<"$colons")"
    sub_expiry="$(awk -F: '$1 == "sub" { print $7; exit }' <<<"$colons")"
    [[ "$pub_caps" == *c* && "$pub_caps" != *s* ]]
    [[ "$sub_caps" == *s* ]]
    [[ -n "$sub_expiry" ]]
}

# verifies: SPEC-0003/AC-11
@test "the built kailos-keyring package ships exactly the committed key files" {
    mkdir -p "$BATS_TEST_TMPDIR/pkg"
    bsdtar -xf "$(keyring_pkg)" -C "$BATS_TEST_TMPDIR/pkg"
    local f d="$BATS_TEST_TMPDIR/pkg/usr/share/pacman/keyrings"
    for f in kailos.gpg kailos-trusted kailos-revoked; do
        [ "$(sha256sum <"$dir/$f")" == "$(sha256sum <"$d/$f")" ]
    done
}
