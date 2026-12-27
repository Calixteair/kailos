#!/usr/bin/env bash
# Shared helpers of the package tests. Load with: load helper
#
# These tests install packages and edit /etc: they refuse to run anywhere but
# in the throwaway container started by tools/pkg/test.sh (marker variable AND
# the file podman creates in every container) or in a kailos-lab VM (marker
# variable AND the file only the lab writes, with its content, AND a hypervisor
# reported by systemd).

in_test_environment() {
    [[ -e /run/.containerenv ]] && return 0
    [[ "$(cat /etc/kailos-lab-vm 2>/dev/null)" == kailos-lab ]] && systemd-detect-virt --vm >/dev/null 2>&1
}

if [[ "${KAILOS_PKG_TEST:-}" != 1 ]] || ! in_test_environment; then
    echo "refusing to run outside the package test container or VM (use: just package-test)" >&2
    exit 1
fi

bats_load_library bats-support
bats_load_library bats-assert

REPO=/repo
PACKAGING=/packaging
INSTALLER=/installer
export REPO PACKAGING INSTALLER
KT_DIR=/tmp/kailos-test
KT_CONF="$KT_DIR/pacman.conf"

# Path of the single package file matching glob $1 under the test repository.
pkg_file() {
    local f
    for f in "$REPO"/$1; do
        [[ -f "$f" && "$f" != *.sig ]] && { printf '%s\n' "$f"; return 0; }
    done
    echo "no package matching $1 in $REPO" >&2
    return 1
}

kailos_pkg() { pkg_file 'kailos-[0-9]*.pkg.tar.zst'; }
keyring_pkg() { pkg_file 'kailos-keyring-*.pkg.tar.zst'; }
test_keyring_pkg() { pkg_file 'kailos-test-keyring-*.pkg.tar.zst'; }

# Primary key fingerprint of the key file $1 (armoured or binary).
primary_fingerprint() {
    gpg --batch --show-keys --with-colons "$1" | awk -F: '/^fpr/ { print $10; exit }'
}

# Fingerprint of the key that made detached signature $2 over file $1 (GNUPGHOME is $3).
signer_of() {
    GNUPGHOME="$3" gpg --batch --status-fd 1 --verify "$2" "$1" 2>/dev/null |
        awk '$2 == "VALIDSIG" { print $NF; exit }'
}

# A scratch GNUPGHOME in directory $1 that trusts the public key file $2.
gpg_home_with() {
    mkdir -p "$1"
    chmod 700 "$1"
    GNUPGHOME="$1" gpg --batch --quiet --import "$2" 2>/dev/null
}

# pacman with the test configuration: only the [options] of the image and the
# [kailos] repository, no network, local files must be signed as well.
pm() { pacman --config "$KT_CONF" --noconfirm "$@"; }

# Install package file $1 without checking its signature: the bootstrap of
# trust, like the keyring of an install medium.
install_unchecked() {
    printf '[options]\nSigLevel = Never\nLocalFileSigLevel = Never\n' >"$KT_DIR/unchecked.conf"
    pacman --config "$KT_DIR/unchecked.conf" --noconfirm -U "$1"
}

# Run once per container: pacman-key, test keyring populated, repository set up
# by the real installer/repo-setup.sh.
bootstrap_trust() {
    [[ -e "$KT_DIR/ready" ]] && return 0
    mkdir -p "$KT_DIR"
    pacman-key --init
    install_unchecked "$(test_keyring_pkg)"  # its install script populates the keyring
    "$INSTALLER/repo-setup.sh" --server "file://$REPO"
    sed -e '/^\[core\]/,$d' -e 's/^LocalFileSigLevel.*/LocalFileSigLevel = Required/' \
        /etc/pacman.conf >"$KT_CONF"
    echo 'Include = /etc/pacman.d/kailos.conf' >>"$KT_CONF"
    touch "$KT_DIR/ready"
}

# Remove the kailOS packages, their cache and the synchronised databases, to start a test from zero.
reset_packages() {
    pacman -Rdd --noconfirm kailos 2>/dev/null || true
    rm -f /var/lib/pacman/sync/kailos.db /var/lib/pacman/sync/kailos.db.sig
    rm -f /var/cache/pacman/pkg/kailos-*  # a cached package would hide a missing or wrong signature
}

# Primary key fingerprint of the key in GNUPGHOME $1.
home_fingerprint() {
    GNUPGHOME="$1" gpg --batch --with-colons --list-keys | awk -F: '/^fpr/ { print $10; exit }'
}

# Fingerprints of the signing subkeys in GNUPGHOME $1, oldest first.
subkey_fingerprints() {
    GNUPGHOME="$1" gpg --batch --with-colons --list-keys |
        awk -F: '$1 == "sub" { want = 1; next } $1 == "fpr" && want { print $10; want = 0 }'
}

# A GNUPGHOME $1 holding a certify-only primary key (no passphrase) and one signing subkey.
new_certify_home() {
    mkdir -p "$1"
    chmod 700 "$1"
    GNUPGHOME="$1" gpg --batch --quiet --passphrase '' \
        --quick-generate-key "$2" ed25519 cert never 2>/dev/null
    add_signing_subkey "$1"
}

# Add a signing subkey to the primary key of GNUPGHOME $1.
add_signing_subkey() {
    GNUPGHOME="$1" gpg --batch --quiet --passphrase '' \
        --quick-add-key "$(home_fingerprint "$1")" ed25519 sign never 2>/dev/null
}

# Build, without makepkg, the keyring package $1 (file) named <$2>-keyring, version $3, from
# public key file $4, trusted file $5 and revoked file $6, with the real install script template.
build_keyring_pkg() {
    local out="$1" name="$2" ver="$3" gpgfile="$4" trusted="$5" revoked="$6"
    local d="$BATS_TEST_TMPDIR/pkgroot-$name-$ver" k=usr/share/pacman/keyrings
    mkdir -p "$d/$k"
    cp "$gpgfile" "$d/$k/$name.gpg"
    cp "$trusted" "$d/$k/$name-trusted"
    cp "$revoked" "$d/$k/$name-revoked"
    sed "s/@KEYRING@/$name/g" "$PACKAGING/kailos-keyring/keyring.install" >"$d/.INSTALL"
    printf 'pkgname = %s-keyring\npkgver = %s-1\npkgdesc = test keyring\narch = any\nbuilddate = 1\npackager = test\nsize = 1\n' \
        "$name" "$ver" >"$d/.PKGINFO"
    bsdtar --zstd -cf "$out" -C "$d" .PKGINFO .INSTALL usr
}

# Validity letter (field 2) of the primary key $1 in pacman's keyring.
pacman_key_validity() {
    gpg --homedir /etc/pacman.d/gnupg --batch --with-colons --list-keys "$1" 2>/dev/null | awk -F: '$1 == "pub" { print $2; exit }'
}
