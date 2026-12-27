#!/usr/bin/env bash
# Build the kailOS pacman packages inside the kailos-dev container
# (rootless podman, makepkg as the unprivileged `builder` user).
#
# Usage: tools/pkg/build.sh             test mode: kailos, kailos-keyring and
#                                       kailos-test-keyring signed with a
#                                       throwaway key, plus the signed
#                                       repository database, into out/repo/
#        tools/pkg/build.sh --release   kailos and kailos-keyring only,
#                                       unsigned, no database, into
#                                       out/release/; needs the release key
#                                       packaging/kailos-keyring/kailos.gpg
#
# Run it through `just packages` (tools/dev/run.sh); it refuses to run on the
# host. The package sources come from `git archive HEAD`; the PKGBUILDs and
# keyring files come from the working tree.
set -euo pipefail

die() { echo "build.sh: $*" >&2; exit 1; }

# Refuse anything but the kailos-dev container: makepkg must never run on the host.
require_container() {
    [[ "${KAILOS_DEV_CONTAINER:-}" == 1 && -f /run/.containerenv ]] \
        || die "run it through 'just packages' (needs the kailos-dev container, never the host)"
}

# Workspace version of HEAD, the version of every package.
workspace_version() {
    local v
    v="$(git show HEAD:Cargo.toml | awk '
        /^\[workspace\.package\]/ { in_section = 1; next }
        /^\[/ { in_section = 0 }
        in_section && /^version[[:space:]]*=/ { gsub(/[" ]/, ""); sub(/^version=/, ""); print; exit }')"
    [[ "$v" =~ ^[0-9]+(\.[0-9]+)*$ ]] || die "unsupported workspace version '$v' (digits and dots only)"
    printf '%s\n' "$v"
}

warn_if_tree_differs() {
    local changed
    changed="$(git status --porcelain -- crates Cargo.toml Cargo.lock rust-toolchain.toml \
        LICENSE-MIT LICENSE-APACHE)"
    [[ -z "$changed" ]] && return 0
    {
        echo "build.sh: WARNING: the package sources come from HEAD, but the working tree differs:"
        echo "build.sh:   ${changed//$'\n'/$'\n'build.sh:   }"
        echo "build.sh: commit these changes to package them."
    } >&2
}

# Generate a throwaway ed25519 signing key (no passphrase) in GNUPGHOME $1; print its fingerprint.
generate_key() {
    local home="$1" uid="$2"
    mkdir -p "$home"
    chmod 700 "$home"
    gpg --homedir "$home" --batch --quiet --passphrase '' \
        --quick-generate-key "$uid" ed25519 sign never >/dev/null 2>&1
    gpg --homedir "$home" --with-colons --list-keys | awk -F: '/^fpr/ { print $10; exit }'
}

# Stage the install script of keyring package directory $1 for keyring $2.
stage_install_script() {
    sed "s/@KEYRING@/$2/g" "$work/packaging/kailos-keyring/keyring.install" >"$1/$2-keyring.install"
}

# Stage a keyring package directory $1 named $2 (<name>-keyring) from the
# public key of fingerprint $4 found in GNUPGHOME $3.
stage_generated_keyring() {
    local dir="$1" name="$2" home="$3" fpr="$4"
    mkdir -p "$dir"
    cp "$work/packaging/kailos-keyring/PKGBUILD" "$dir/PKGBUILD"
    gpg --homedir "$home" --export "$fpr" >"$dir/$name.gpg"
    printf '%s:4:\n' "$fpr" >"$dir/$name-trusted"
    : >"$dir/$name-revoked"
    stage_install_script "$dir" "$name"
}

# Stage the release keyring package directory $1 from the committed key files.
stage_release_keyring() {
    local dir="$1" src="$work/packaging/kailos-keyring" f
    mkdir -p "$dir"
    cp "$src/PKGBUILD" "$dir/PKGBUILD"
    for f in kailos.gpg kailos-trusted kailos-revoked; do
        [[ -f "$src/$f" ]] || die "$f missing in packaging/kailos-keyring (release key ceremony, docs/process/release-key.md)"
        cp "$src/$f" "$dir/$f"
    done
    stage_install_script "$dir" kailos
}

# makepkg in directory $1; extra arguments are passed through.
make_package() {
    local dir="$1"
    shift
    (cd "$dir" && makepkg --force --noconfirm --noprogressbar "$@")
}

# Runs as `builder`: build everything into $work/repo (test mode) or $work/release.
build_as_builder() {
    local mode="$1"
    HOME="$(getent passwd builder | cut -d: -f6)"
    export HOME GNUPGHOME="$work/gnupg" PKGDEST="$work/pkgs"
    export PACKAGER="kailOS build <noreply@invalid>"
    trap 'gpgconf --kill gpg-agent 2>/dev/null || true' EXIT
    mkdir -p "$PKGDEST"
    if [[ "$mode" == release ]]; then
        stage_release_keyring "$work/keyring"
        make_package "$work/kailos"
        make_package "$work/keyring"
        mkdir -p "$work/release" && mv "$PKGDEST"/*.pkg.tar.zst "$work/release/"
    else
        build_test_repository
    fi
}

build_test_repository() {
    local test_fpr stand_in_fpr
    test_fpr="$(generate_key "$GNUPGHOME" 'kailOS test repository (throwaway)')"
    stage_generated_keyring "$work/test-keyring" kailos-test "$GNUPGHOME" "$test_fpr"
    if [[ -f "$work/packaging/kailos-keyring/kailos.gpg" ]]; then
        stage_release_keyring "$work/keyring"
    else
        echo "build.sh: WARNING: kailos.gpg is absent (release key not created yet): kailos-keyring is built from a throwaway stand-in key and must never leave out/" >&2
        stand_in_fpr="$(generate_key "$work/stand-in" 'kailOS stand-in keyring (throwaway)')"
        stage_generated_keyring "$work/keyring" kailos "$work/stand-in" "$stand_in_fpr"
    fi
    export GPGKEY="$test_fpr"
    make_package "$work/kailos" --sign
    make_package "$work/keyring" --sign
    KAILOS_KEYRING_NAME=kailos-test make_package "$work/test-keyring" --sign
    mkdir -p "$work/repo"
    mv "$PKGDEST"/* "$work/repo/"
    (cd "$work/repo" && repo-add --quiet --sign --verify --key "$test_fpr" kailos.db.tar.zst ./*.pkg.tar.zst)
    gpg --homedir "$GNUPGHOME" --armor --export "$test_fpr" >"$work/repo/test-key.asc"
}

# Publish directory $1 as $2, replacing whatever was there (never reuse stale output).
publish() {
    local from="$1" to="$2" f
    rm -rf "$to.new" "$to"
    mkdir -p "$to.new"
    for f in "$from"/*; do
        case "$f" in
            *.db.tar.zst* | *.files.tar.zst*) ;;  # the dereferenced copies below are enough
            *) cp -L "$f" "$to.new/" ;;
        esac
    done
    mv "$to.new" "$to"
}

# Runs as root: prepare the build directory, run the build as builder, publish.
build_as_root() {
    local mode="$1" version epoch out
    cd "$(git rev-parse --show-toplevel)"
    version="$(workspace_version)"
    warn_if_tree_differs
    work="$(mktemp -d /tmp/kailos-pkg.XXXXXX)"
    trap 'rm -rf "$work"' EXIT
    mkdir "$work/kailos"
    git archive --format=tar.gz --prefix="kailos-$version/" \
        -o "$work/kailos/kailos-$version.tar.gz" HEAD
    cp -R packaging "$work/packaging"
    cp packaging/kailos/PKGBUILD "$work/kailos/PKGBUILD"
    cp "${BASH_SOURCE[0]}" "$work/build.sh"
    chown -R builder: "$work"
    epoch="$(git log -1 --format=%ct HEAD)"
    runuser -u builder -- env "PATH=$PATH" "RUSTUP_HOME=$RUSTUP_HOME" "CARGO_HOME=$CARGO_HOME" \
        "SOURCE_DATE_EPOCH=$epoch" "KAILOS_PKGVER=$version" \
        bash "$work/build.sh" --as-builder "$mode" "$work"
    out=out/repo
    [[ "$mode" == release ]] && out=out/release
    mkdir -p out
    publish "$work/${out#out/}" "$out"
    # Lets tools/pkg/test.sh tell which commit the test repository was built from.
    [[ "$mode" == release ]] || git rev-parse HEAD >"$out/.source-commit"
    echo "build.sh: $(find "$out" -name '*.pkg.tar.zst' | wc -l) packages in $out/"
}

main() {
    case "${1:-}" in
        --as-builder)
            work="$3"
            build_as_builder "$2"
            ;;
        '' | --release)
            require_container
            [[ "$(id -u)" == 0 ]] || die "must run as the container root"
            if [[ "${1:-}" == --release ]]; then build_as_root release; else build_as_root test; fi
            ;;
        *) die "usage: build.sh [--release]" ;;
    esac
}

main "$@"
