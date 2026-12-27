#!/usr/bin/env bash
# Stage 4 of the CI (release.yml): sign the release packages, build and sign the
# repository database, then upload everything to the fixed `repo` release.
#
# Usage: publish.sh sign <release-dir> <out-dir>
#        publish.sh upload <out-dir>
#
# `sign` reads the signing subkey from $RELEASE_SIGNING_SUBKEY (armoured output of
# `gpg --export-secret-subkeys`), only from the environment, and imports it into
# a temporary GNUPGHOME removed on exit. It signs with gpg and nothing else: no
# code coming from the packages or from dependencies runs in this process. The
# database is built by repo-add in a container without network or key, which sees
# the packages read-only and writes only into an empty directory of its own; what
# comes out is checked (regular files, expected names, packages and SHA-256 sums
# listed in the database) before it is signed.
# `upload` never sees the key; it needs `gh` with GH_TOKEN and GITHUB_REPOSITORY.
# It refuses links, anything unexpected and packages without signature.
#
# Environment: KAILOS_KEYRING_DIR (default packaging/kailos-keyring),
# KAILOS_RELEASE_TAG (default repo), KAILOS_REPO_ADD (run repo-add through this
# command instead of the container: tests only).
set -euo pipefail

# Arch Linux image pinned by digest (index of archlinux:latest, taken 2026-12-22).
# To update it: podman pull docker.io/library/archlinux:latest, then
# podman image inspect --format '{{.Digest}}' docker.io/library/archlinux:latest
readonly ARCH_IMAGE=docker.io/library/archlinux@sha256:ff915a70e9b20e35d4bd0b596df4d5955ad252c3df03b9fcc8f71890ea5ae334
readonly PKG_RE='^[A-Za-z0-9@._+-]+\.pkg\.tar\.zst$'
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
keyring_dir="${KAILOS_KEYRING_DIR:-$here/../../packaging/kailos-keyring}"
release_tag="${KAILOS_RELEASE_TAG:-repo}"
scratch=()

die() {
    echo "publish: $*" >&2
    exit 1
}

cleanup() {
    local d
    for d in "${scratch[@]}"; do
        GNUPGHOME="$d" gpgconf --kill all 2>/dev/null || true
        rm -rf "$d"
    done
}
trap cleanup EXIT

# Create a private directory (a GNUPGHOME, a work area) and store its path in the
# variable named $1.
new_private_dir() {
    local -n path="$1"
    path="$(mktemp -d)"
    chmod 700 "$path"
    scratch+=("$path")
}

# Print the fingerprint recorded in kailos-trusted (<fingerprint>:4:).
trusted_fingerprint() {
    local fp
    fp="$(awk -F: 'NF { print $1; exit }' "$keyring_dir/kailos-trusted")"
    [[ "$fp" =~ ^[0-9A-F]{40}$ ]] || die "kailos-trusted does not hold a 40-digit upper-case fingerprint"
    printf '%s\n' "$fp"
}

# Print the fingerprint of the usable signing subkey of the current GNUPGHOME.
signing_subkey() {
    gpg --batch --with-colons --list-secret-keys 2>/dev/null |
        awk -F: '/^ssb:/ { want = ($12 == "s" && $15 == "+"); next }
                 want && /^fpr:/ { print $10; exit }'
}

# Copy the unsigned packages of $1 into $2 (empty or new); refuse anything else.
stage_packages() {
    local src="$1" dest="$2" f name
    [[ -d "$src" ]] || die "$src is not a directory"
    compgen -G "$src/*" >/dev/null || die "no package in $src"
    mkdir -p "$dest"
    [[ -z "$(ls -A "$dest")" ]] || die "$dest is not empty"
    for f in "$src"/*; do
        name="$(basename "$f")"
        [[ -f "$f" && ! -L "$f" && "$name" =~ $PKG_RE ]] \
            || die "unexpected entry in $src: $name (only unsigned *.pkg.tar.zst files)"
        cp -- "$f" "$dest/$name"
    done
}

# Import the secret subkey from the environment into the current GNUPGHOME and
# check it against the committed fingerprint.
import_and_check() {
    local fp="$1"
    [[ -n "${RELEASE_SIGNING_SUBKEY:-}" ]] || die "RELEASE_SIGNING_SUBKEY is empty"
    gpg --batch --quiet --import <<<"$RELEASE_SIGNING_SUBKEY" || die "the signing subkey could not be imported"
    unset RELEASE_SIGNING_SUBKEY
    "$here/check-release-key.sh" --expect "$fp" || die "the release key is not acceptable"
}

# Detached binary signature of every file given.
sign_files() {
    local subkey f
    subkey="$(signing_subkey)"
    [[ -n "$subkey" ]] || die "no usable signing subkey"
    for f in "$@"; do
        gpg --batch --yes --quiet --pinentry-mode loopback --passphrase '' \
            --local-user "$subkey!" --detach-sign --output "$f.sig" "$f" \
            || die "signing $(basename "$f") failed"
    done
}

# Pull the pinned image: done before the key is imported, so that the network is
# used while no secret is in the process.
pull_image() {
    [[ -n "${KAILOS_REPO_ADD:-}" ]] && return 0
    podman pull --quiet "$ARCH_IMAGE" >/dev/null || die "could not pull $ARCH_IMAGE"
}

# Run repo-add on the packages of $1, which it only reads; it writes into $2.
run_repo_add() {
    local pkgs="$1" dbdir="$2"
    if [[ -n "${KAILOS_REPO_ADD:-}" ]]; then
        (cd "$dbdir" && "$KAILOS_REPO_ADD" kailos.db.tar.zst "$pkgs"/*.pkg.tar.zst)
    else
        podman run --rm --pull=never --network none --cap-drop all --security-opt no-new-privileges \
            --read-only --tmpfs /tmp --volume "$pkgs:/pkgs:ro" --volume "$dbdir:/db" --workdir /db \
            "$ARCH_IMAGE" bash -c 'repo-add kailos.db.tar.zst /pkgs/*.pkg.tar.zst'
    fi
}

# "<sha256>  <file name>" lines of the packages of $1, sorted.
package_sums() {
    (cd "$1" && sha256sum -- *.pkg.tar.zst) | LC_ALL=C sort
}

# The same lines, read from the desc entries of the database archive $1 without
# extracting anything to disk.
database_sums() {
    tar --zstd -xOf "$1" --wildcards -- '*/desc' 2>/dev/null |
        awk '/^%FILENAME%$/ { getline fn; next } /^%SHA256SUM%$/ { getline sum; print sum "  " fn }' |
        LC_ALL=C sort
}

# Build kailos.db and kailos.files from the packages of $1 (which already holds
# signatures) without key access, and add them to $1 as regular files, after
# checking what the container returned.
build_database() {
    local dir="$1" dbdir name expected
    new_private_dir dbdir
    expected="$(package_sums "$dir")"
    run_repo_add "$dir" "$dbdir" || die "repo-add failed"
    # repo-add also makes kailos.db and kailos.files symlinks: not accepted, dropped.
    for name in db files; do
        if [[ -L "$dbdir/kailos.$name" ]]; then rm -f "$dbdir/kailos.$name"; fi
    done
    [[ "$(find "$dbdir" -mindepth 1 -maxdepth 1 -printf '%f\n' | LC_ALL=C sort)" == $'kailos.db.tar.zst\nkailos.files.tar.zst' ]] \
        || die "repo-add did not leave exactly kailos.db.tar.zst and kailos.files.tar.zst"
    for name in db files; do
        [[ -f "$dbdir/kailos.$name.tar.zst" && ! -L "$dbdir/kailos.$name.tar.zst" ]] \
            || die "kailos.$name.tar.zst is not a regular file"
        [[ "$(database_sums "$dbdir/kailos.$name.tar.zst")" == "$expected" ]] \
            || die "kailos.$name does not list exactly the packages of the release with their SHA-256 sums"
        cp -- "$dbdir/kailos.$name.tar.zst" "$dir/kailos.$name"
    done
}

# Fail unless $1 holds exactly a publication: regular files only, packages each
# with its signature, the two database files each with theirs, nothing else.
check_publish_dir() {
    local dir="$1" f name target pkgs=0
    local -A have=()
    while IFS= read -r -d '' f; do
        name="$(basename "$f")"
        [[ -f "$f" && ! -L "$f" ]] || die "$name in $dir is not a regular file"
        have["$name"]=1
    done < <(find "$dir" -mindepth 1 -maxdepth 1 -print0)
    for name in kailos.db kailos.files; do
        [[ -n "${have[$name]:-}" ]] || die "$name is missing in $dir"
    done
    for name in "${!have[@]}"; do
        target="${name%.sig}"
        if [[ "$name" == *.sig ]]; then
            [[ "$target" =~ $PKG_RE || "$target" == kailos.db || "$target" == kailos.files ]] \
                || die "unexpected entry in $dir: $name"
            [[ -n "${have[$target]:-}" ]] || die "$name has no file to verify"
        else
            [[ "$name" =~ $PKG_RE || "$name" == kailos.db || "$name" == kailos.files ]] \
                || die "unexpected entry in $dir: $name"
            [[ -n "${have[$name.sig]:-}" ]] || die "$name has no signature"
            if [[ "$name" =~ $PKG_RE ]]; then pkgs=$((pkgs + 1)); fi
        fi
    done
    ((pkgs > 0)) || die "no package in $dir"
}

# Every signature of $1 must be good and made by a key certified by the primary
# key $2, checked against the committed public key only.
verify_signatures() {
    local dir="$1" fp="$2" verify_home sig status
    new_private_dir verify_home
    GNUPGHOME="$verify_home" gpg --batch --quiet --import "$keyring_dir/kailos.gpg" \
        || die "kailos.gpg could not be imported"
    for sig in "$dir"/*.sig; do
        status="$(GNUPGHOME="$verify_home" gpg --batch --status-fd 1 --verify "$sig" "${sig%.sig}" 2>/dev/null)" \
            || die "bad signature: $(basename "$sig")"
        grep -q '^\[GNUPG:\] GOODSIG ' <<<"$status" || die "no good signature: $(basename "$sig")"
        [[ "$(awk '/^\[GNUPG:\] VALIDSIG /{ print $NF }' <<<"$status")" == "$fp" ]] \
            || die "$(basename "$sig") is not signed under the primary key of kailos-trusted"
    done
}

cmd_sign() {
    [[ $# -eq 2 ]] || die "usage: publish.sh sign <release-dir> <out-dir>"
    local release_dir="$1" out_dir="$2" fp signing_home
    fp="$(trusted_fingerprint)"
    stage_packages "$release_dir" "$out_dir"
    out_dir="$(cd "$out_dir" && pwd)" # podman wants an absolute volume path
    pull_image
    new_private_dir signing_home
    export GNUPGHOME="$signing_home"
    import_and_check "$fp"
    sign_files "$out_dir"/*.pkg.tar.zst
    build_database "$out_dir"
    sign_files "$out_dir/kailos.db" "$out_dir/kailos.files"
    unset GNUPGHOME
    check_publish_dir "$out_dir"
    verify_signatures "$out_dir" "$fp"
    echo "publish: signed and verified: $(find "$out_dir" -type f | wc -l) files"
}

release_assets() {
    gh release view "$release_tag" --repo "$GITHUB_REPOSITORY" --json assets --jq '.assets[].name'
}

# Create the release holding the repository when it is missing. It is a
# pre-release, never marked "Latest": it is a package index, not a version.
ensure_release() {
    if gh release view "$release_tag" --repo "$GITHUB_REPOSITORY" >/dev/null 2>&1; then return 0; fi
    local target=()
    if [[ -n "${GITHUB_SHA:-}" ]]; then target=(--target "$GITHUB_SHA"); fi
    gh release create "$release_tag" --repo "$GITHUB_REPOSITORY" "${target[@]}" \
        --prerelease --latest=false --title "kailOS package repository" \
        --notes "Signed pacman repository. Files are replaced by each release; use pacman, not this page."
}

# Fail when the published asset $1 differs from the local file $2.
compare_existing() {
    local name="$1" file="$2" tmp
    tmp="$(mktemp -d)"
    scratch+=("$tmp")
    gh release download "$release_tag" --repo "$GITHUB_REPOSITORY" --pattern "$name" --dir "$tmp" >/dev/null
    cmp -s "$tmp/$name" "$file" || die "$name already exists with other content, refusing to overwrite it"
}

# Upload packages, never overwriting an existing one, then their signatures.
# Signing twice gives two different signatures, so after an interrupted run the
# signatures are replaced: the packages they cover are known to be identical.
upload_packages() {
    local dir="$1" existing f name todo=()
    existing="$(release_assets)"
    for f in "$dir"/*.pkg.tar.zst; do
        name="$(basename "$f")"
        if grep -qxF -- "$name" <<<"$existing"; then
            compare_existing "$name" "$f"
            echo "publish: $name already published, identical"
        else
            todo+=("$f")
        fi
    done
    if ((${#todo[@]})); then
        gh release upload "$release_tag" --repo "$GITHUB_REPOSITORY" "${todo[@]}"
    fi
    gh release upload "$release_tag" --repo "$GITHUB_REPOSITORY" --clobber "$dir"/*.pkg.tar.zst.sig
}

# The database goes last, file by file, replacing the previous one.
upload_database() {
    local dir="$1" name
    for name in kailos.files kailos.files.sig kailos.db kailos.db.sig; do
        gh release upload "$release_tag" --repo "$GITHUB_REPOSITORY" --clobber "$dir/$name"
    done
}

cmd_upload() {
    [[ $# -eq 1 && -d "$1" ]] || die "usage: publish.sh upload <out-dir>"
    [[ -n "${GITHUB_REPOSITORY:-}" ]] || die "GITHUB_REPOSITORY is empty"
    check_publish_dir "$1"
    ensure_release
    upload_packages "$1"
    upload_database "$1"
}

case "${1:-}" in
    sign) shift; cmd_sign "$@" ;;
    upload) shift; cmd_upload "$@" ;;
    *) die "usage: publish.sh sign <release-dir> <out-dir> | upload <out-dir>" ;;
esac
