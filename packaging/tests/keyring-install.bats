#!/usr/bin/env bats
# SPEC-0003 AC-12, AC-5: the keyring package populates pacman's keyring on
# install and upgrade (the install script of archlinux-keyring), so a new
# signing subkey shipped in an update is accepted and revoked keys are
# disabled. The packages are assembled by hand from the real install script
# template (makepkg cannot run as root here). Runs only in the test container.

setup_file() {
    load helper
    bootstrap_trust
}

setup() {
    load helper
    up="$KT_DIR/up"
    rm -rf "$up"
    mkdir -p "$up/repo"
    home="$BATS_TEST_TMPDIR/gnupg"
}

# A pacman configuration with one repository, kailos-up, served from $up/repo.
up_conf() {
    printf '[options]\nArchitecture = auto\n\n[kailos-up]\nSigLevel = Required TrustedOnly\nServer = file://%s/repo\n' "$up" >"$up/pacman.conf"
}

# A database of the kailos package in $up/repo, signed by subkey $1 of $home.
publish_up_db() {
    rm -f "$up"/repo/*
    cp "$(kailos_pkg)" "$up/repo/"
    (cd "$up/repo" && repo-add --quiet kailos-up.db.tar.zst ./kailos-[0-9]*.pkg.tar.zst)
    GNUPGHOME="$home" gpg --batch --quiet --local-user "$1!" \
        --detach-sign -o "$up/repo/kailos-up.db.sig" "$up/repo/kailos-up.db.tar.zst"
    chmod -R a+rX "$up"
}

# verifies: SPEC-0003/AC-12
@test "installing the test keyring leaves its key known and trusted" {
    local fpr
    fpr="$(primary_fingerprint "$REPO/test-key.asc")"
    run pacman_key_validity "$fpr"
    assert_output --regexp '^[fu]$'
}

# verifies: SPEC-0003/AC-12
@test "a key removed from pacman's keyring comes back when the package is reinstalled" {
    local fpr
    fpr="$(primary_fingerprint "$REPO/test-key.asc")"
    pacman-key --delete "$fpr"
    run pacman_key_validity "$fpr"
    assert_output ""
    pacman -Rdd --noconfirm kailos-test-keyring
    install_unchecked "$(test_keyring_pkg)"
    run pacman_key_validity "$fpr"
    assert_output --regexp '^[fu]$'
}

# verifies: SPEC-0003/AC-12
@test "the install script does nothing and succeeds without an initialised pacman keyring" {
    local d="$BATS_TEST_TMPDIR/empty"
    mkdir -p "$d/pkg"
    bsdtar -xf "$(test_keyring_pkg)" -C "$d/pkg" .INSTALL
    run bash -c "cd '$d' && . pkg/.INSTALL && post_install && post_upgrade"
    assert_success
    assert_output ""
}

# verifies: SPEC-0003/AC-5
@test "upgrading the keyring with a second signing subkey makes a database signed by it acceptable" {
    new_certify_home "$home" 'upgrade test (throwaway)'
    local fpr new_sub
    fpr="$(home_fingerprint "$home")"
    printf '%s:4:\n' "$fpr" >"$up/trusted"
    : >"$up/revoked"
    GNUPGHOME="$home" gpg --batch --export "$fpr" >"$up/v1.gpg"
    build_keyring_pkg "$up/up-1.pkg.tar.zst" kailos-up 1 "$up/v1.gpg" "$up/trusted" "$up/revoked"
    install_unchecked "$up/up-1.pkg.tar.zst"

    add_signing_subkey "$home"
    new_sub="$(subkey_fingerprints "$home" | tail -n 1)"
    publish_up_db "$new_sub"
    up_conf
    run pacman --config "$up/pacman.conf" --noconfirm -Sy
    assert_failure

    GNUPGHOME="$home" gpg --batch --export "$fpr" >"$up/v2.gpg"
    build_keyring_pkg "$up/up-2.pkg.tar.zst" kailos-up 2 "$up/v2.gpg" "$up/trusted" "$up/revoked"
    install_unchecked "$up/up-2.pkg.tar.zst"
    run pacman --config "$up/pacman.conf" --noconfirm -Sy
    assert_success
}

# verifies: SPEC-0003/AC-5
@test "a key listed in the revoked file is disabled by the install script" {
    new_certify_home "$home" 'revoked test (throwaway)'
    local fpr
    fpr="$(home_fingerprint "$home")"
    GNUPGHOME="$home" gpg --batch --export "$fpr" >"$up/k.gpg"
    printf '%s:4:\n' "$fpr" >"$up/trusted"
    : >"$up/revoked"
    build_keyring_pkg "$up/rv-1.pkg.tar.zst" kailos-rv 1 "$up/k.gpg" "$up/trusted" "$up/revoked"
    install_unchecked "$up/rv-1.pkg.tar.zst"
    run pacman_key_validity "$fpr"
    assert_output --regexp '^[fu]$'

    printf '%s\n' "$fpr" >"$up/revoked"
    build_keyring_pkg "$up/rv-2.pkg.tar.zst" kailos-rv 2 "$up/k.gpg" "$up/trusted" "$up/revoked"
    install_unchecked "$up/rv-2.pkg.tar.zst"
    run bash -c "gpg --homedir /etc/pacman.d/gnupg --batch --with-colons --list-keys '$fpr' | awk -F: '\$1 == \"pub\" { print \$12 }'"
    assert_output --partial D
}
