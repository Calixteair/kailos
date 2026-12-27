#!/usr/bin/env bats
# SPEC-0003 AC-2, AC-12: everything is signed with the throwaway test key; the
# test key lives only in kailos-test-keyring. Runs only in the test container.

setup() {
    load helper
    gnupg="$BATS_TEST_TMPDIR/gnupg"
    gpg_home_with "$gnupg" "$REPO/test-key.asc"
    test_fpr="$(primary_fingerprint "$REPO/test-key.asc")"
}

# Keyring files of package $1, extracted into $BATS_TEST_TMPDIR/$2.
extract_keyring() {
    mkdir -p "$BATS_TEST_TMPDIR/$2"
    bsdtar -xf "$1" -C "$BATS_TEST_TMPDIR/$2" usr/share/pacman/keyrings
}

# verifies: SPEC-0003/AC-2
@test "every package is signed by the test key" {
    local pkg
    for pkg in "$(kailos_pkg)" "$(keyring_pkg)" "$(test_keyring_pkg)"; do
        run signer_of "$pkg" "$pkg.sig" "$gnupg"
        assert_output "$test_fpr"
    done
}

# verifies: SPEC-0003/AC-2
@test "the database and the files database are signed by the test key" {
    local f
    for f in kailos.db kailos.files; do
        run signer_of "$REPO/$f" "$REPO/$f.sig" "$gnupg"
        assert_output "$test_fpr"
    done
}

# verifies: SPEC-0003/AC-2
@test "the signer is never the key shipped in kailos-keyring" {
    extract_keyring "$(keyring_pkg)" release
    local release_fpr
    release_fpr="$(primary_fingerprint "$BATS_TEST_TMPDIR/release/usr/share/pacman/keyrings/kailos.gpg")"
    [ -n "$release_fpr" ]
    [ "$release_fpr" != "$test_fpr" ]
    run signer_of "$(kailos_pkg)" "$(kailos_pkg).sig" "$gnupg"
    refute_output "$release_fpr"
}

# verifies: SPEC-0003/AC-12
@test "the test key is shipped by kailos-test-keyring, under its own names" {
    extract_keyring "$(test_keyring_pkg)" test
    local dir="$BATS_TEST_TMPDIR/test/usr/share/pacman/keyrings"
    run primary_fingerprint "$dir/kailos-test.gpg"
    assert_output "$test_fpr"
    run cat "$dir/kailos-test-trusted"
    assert_output "$test_fpr:4:"
    [ ! -s "$dir/kailos-test-revoked" ]
}

# verifies: SPEC-0003/AC-12
@test "kailos-keyring contains no test key" {
    extract_keyring "$(keyring_pkg)" release
    local dir="$BATS_TEST_TMPDIR/release/usr/share/pacman/keyrings"
    run bash -c "gpg --batch --show-keys --with-colons '$dir/kailos.gpg' | grep -c '$test_fpr'"
    assert_output 0
    run grep -c "$test_fpr" "$dir/kailos-trusted"
    assert_output 0
    [ ! -e "$dir/kailos-test.gpg" ]
}
