#!/usr/bin/env bats
# SPEC-0003 AC-5: pacman refuses unsigned and wrongly signed packages and
# databases. Every refusal is paired with a baseline that installs from the
# untouched repository, so a refusal is not a broken setup. Runs only in the
# test container.

setup_file() {
    load helper
    bootstrap_trust
    # A second key that pacman trusts, able to sign what the test breaks one piece at a time.
    new_certify_home "$KT_DIR/x-gnupg" 'trusted test signer (throwaway)'
    GNUPGHOME="$KT_DIR/x-gnupg" gpg --batch --armor --export >"$KT_DIR/x.asc"
    pacman-key --add "$KT_DIR/x.asc"
    pacman-key --lsign-key "$(home_fingerprint "$KT_DIR/x-gnupg")"
}

setup() {
    load helper
    reset_packages
    # Readable by the unprivileged download user of pacman, unlike $BATS_TEST_TMPDIR.
    bad="$KT_DIR/bad"
    rm -rf "$bad"
    mkdir -p "$bad"
    cp -R "$REPO"/. "$bad"/
    x_home="$KT_DIR/x-gnupg"
    unknown="$BATS_TEST_TMPDIR/unknown-gnupg"
    mkdir -p "$unknown"
    chmod 700 "$unknown"
}

teardown() {
    "$INSTALLER/repo-setup.sh" --server "file://$REPO"
    sed -i 's/^SigLevel.*/SigLevel = Required DatabaseOptional/' "$KT_CONF"
}

# Point the [kailos] repository at the copy in $bad.
serve_bad() { "$INSTALLER/repo-setup.sh" --server "file://$bad"; }

# Add 1 to the byte at offset $2 of file $1.
flip_byte() {
    local old new
    old="$(od -An -tu1 -j"$2" -N1 "$1" | tr -d ' ')"
    new="$(((old + 1) % 256))"
    printf '%b' "\\x$(printf '%02x' "$new")" | dd of="$1" bs=1 seek="$2" conv=notrunc status=none
}

# A fresh key unknown to pacman; detached-sign file $1 into $2 with it.
sign_with_unknown_key() {
    GNUPGHOME="$unknown" gpg --batch --quiet --passphrase '' \
        --quick-generate-key 'unknown signer (throwaway)' ed25519 sign never 2>/dev/null
    rm -f "$2"
    GNUPGHOME="$unknown" gpg --batch --quiet --detach-sign -o "$2" "$1"
}

refute_installed() {
    run pacman -Q kailos
    assert_failure
}

# Sign file $1 into $2 with the trusted key X of the throwaway home $x_home.
x_sign() {
    rm -f "$2"
    GNUPGHOME="$x_home" gpg --batch --quiet --detach-sign -o "$2" "$1"
}

# Rebuild the database of $bad from its packages and sign it with X.
rebuild_bad_db() {
    rm -f "$bad"/kailos.db* "$bad"/kailos.files*
    (cd "$bad" && repo-add --quiet kailos.db.tar.zst ./*.pkg.tar.zst)
    x_sign "$bad/kailos.db.tar.zst" "$bad/kailos.db.sig"
    chmod -R a+rX "$bad"
}

# $bad becomes a repository whose packages and database are all signed by X,
# a key pacman trusts: the only thing wrong in the tests below is what they break.
sign_bad_repo_with_x() {
    local pkg
    rm -f "$bad"/*.sig
    for pkg in "$bad"/*.pkg.tar.zst; do x_sign "$pkg" "$pkg.sig"; done
    rebuild_bad_db
}

# The package file of kailos in $bad.
bad_pkg() { printf '%s\n' "$bad/$(basename "$(kailos_pkg)")"; }

# verifies: SPEC-0003/AC-5
@test "baseline: a repository signed by a trusted key installs through pacman -Sy" {
    sign_bad_repo_with_x
    serve_bad
    run pm -Sy kailos
    assert_success
    run pacman -Q kailos
    assert_success
}

# verifies: SPEC-0003/AC-5
@test "through the repository, a package without signature is refused" {
    sign_bad_repo_with_x
    rm "$(bad_pkg).sig"
    rebuild_bad_db  # repo-add embeds the signature file it finds: drop it from the database too
    serve_bad
    run pm -Sy kailos
    assert_failure
    assert_output --regexp "missing required signature|failed retrieving file"
    refute_installed
}

# verifies: SPEC-0003/AC-5
@test "through the repository, a package signed by an unknown key is refused" {
    sign_bad_repo_with_x
    sign_with_unknown_key "$(bad_pkg)" "$(bad_pkg).sig"
    rebuild_bad_db
    serve_bad
    run pm -Sy kailos
    assert_failure
    assert_output --partial "required key missing from keyring"
    refute_installed
}

# verifies: SPEC-0003/AC-5
@test "through the repository, a tampered package listed in a signed database is refused" {
    sign_bad_repo_with_x
    flip_byte "$(bad_pkg)" 4000
    rebuild_bad_db
    serve_bad
    run pm -Sy kailos
    assert_failure
    assert_output --partial "invalid or corrupted package (PGP signature)"
    refute_installed
}

# verifies: SPEC-0003/AC-5
@test "an unsigned database is refused" {
    rm "$bad/kailos.db.sig"
    serve_bad
    run pm -Sy kailos
    assert_failure
    assert_output --partial "failed retrieving file 'kailos.db.sig'"
    refute_installed
}

# verifies: SPEC-0003/AC-5
@test "a database with a tampered signature is refused" {
    flip_byte "$bad/kailos.db.sig" 20
    serve_bad
    run pm -Sy kailos
    assert_failure
    assert_output --partial "invalid or corrupted database (PGP signature)"
    refute_installed
}

# verifies: SPEC-0003/AC-5
@test "a tampered database is refused" {
    flip_byte "$bad/kailos.db" 30
    serve_bad
    run pm -Sy kailos
    assert_failure
    assert_output --partial "invalid or corrupted database (PGP signature)"
    refute_installed
}

# verifies: SPEC-0003/AC-5
@test "a database signed by an unknown key is refused" {
    sign_with_unknown_key "$bad/kailos.db" "$bad/kailos.db.sig"
    serve_bad
    run pm -Sy kailos
    assert_failure
    assert_output --partial "is unknown"
    assert_output --partial "invalid or corrupted database (PGP signature)"
    refute_installed
}

# verifies: SPEC-0003/AC-5
@test "a database signed by a known but untrusted key is refused, even under a global TrustAll" {
    sign_with_unknown_key "$bad/kailos.db" "$bad/kailos.db.sig"
    GNUPGHOME="$unknown" gpg --batch --armor --export >"$unknown/key.asc"
    pacman-key --add "$unknown/key.asc"
    sed -i 's/^SigLevel.*/SigLevel = Optional TrustAll/' "$KT_CONF"
    serve_bad
    run pm -Sy kailos
    assert_failure
    assert_output --partial "invalid or corrupted database (PGP signature)"
    refute_installed
}
