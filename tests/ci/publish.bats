#!/usr/bin/env bats
# SPEC-0003 AC-6, AC-9, AC-10: tools/pkg/publish.sh signs with the subkey from
# the environment, checks every signature against the committed public key, and
# uploads packages first and the database last, never replacing a package.
# Throwaway keys, a fake `gh` and a directory standing in for the release.

# The repo-add stand-ins are scripts written from single-quoted strings.
# shellcheck disable=SC2016
setup() {
    load ../test_helper
    publish="$REPO_ROOT/tools/pkg/publish.sh"
    homes=()
    offline="" ci=""
    work="$BATS_TEST_TMPDIR"
    command -v repo-add >/dev/null || skip "needs repo-add (kailos-dev container)"
    real_repo_add="$(command -v repo-add)"
    real_gpg="$(command -v gpg)"
    export KAILOS_REPO_ADD=repo-add
    # Private TMPDIR (short: gpg-agent sockets): publish.sh leaves nothing in it,
    # whatever other processes do in /tmp.
    TMPDIR="$(mktemp -d /tmp/kpub.XXXXXX)"
    export TMPDIR
    export KAILOS_KEYRING_DIR="$work/keyring"
    make_keys
    make_fake_gh
    make_release_dir
}

teardown() {
    local h
    rm -rf "$TMPDIR"
    for h in "${homes[@]}"; do
        GNUPGHOME="$h" gpgconf --kill all 2>/dev/null || true
        rm -rf "$h"
    done
}

# Empty keyring in a short path (gpg-agent sockets live there); path stored in
# the variable named $1.
new_home() {
    local -n out="$1"
    out="$(mktemp -d /tmp/kgpg.XXXXXX)"
    chmod 700 "$out"
    homes+=("$out")
}

# Throwaway release key: offline keyring (primary + subkey), CI keyring (stub +
# subkey), armoured secret subkey in RELEASE_SIGNING_SUBKEY, public key and
# fingerprint in a keyring directory like packaging/kailos-keyring.
make_keys() {
    local fp
    new_home offline
    new_home ci
    local g=(gpg --batch --quiet --pinentry-mode loopback --passphrase '')
    GNUPGHOME="$offline" "${g[@]}" --quick-generate-key "kailOS release signing" ed25519 cert never 2>/dev/null
    fp="$(GNUPGHOME="$offline" gpg --batch --with-colons --list-keys 2>/dev/null | awk -F: '/^fpr/{print $10; exit}')"
    GNUPGHOME="$offline" "${g[@]}" --quick-add-key "$fp" ed25519 sign 1y 2>/dev/null
    RELEASE_SIGNING_SUBKEY="$(GNUPGHOME="$offline" gpg --batch --armor --export-secret-subkeys 2>/dev/null)"
    export RELEASE_SIGNING_SUBKEY
    mkdir -p "$KAILOS_KEYRING_DIR"
    GNUPGHOME="$offline" gpg --batch --export >"$KAILOS_KEYRING_DIR/kailos.gpg" 2>/dev/null
    printf '%s:4:\n' "$fp" >"$KAILOS_KEYRING_DIR/kailos-trusted"
}

# Minimal valid package $1 (name) $2 (version) in directory $3, description $4.
make_package() {
    local name="$1" ver="$2" dir="$3" desc="${4:-test}" stage
    stage="$(mktemp -d "$work/pkg.XXXXXX")"
    printf 'pkgname = %s\npkgbase = %s\npkgver = %s\npkgdesc = %s\nurl = https://example.invalid\nbuilddate = 1\npackager = Test\nsize = 1\narch = any\n' \
        "$name" "$name" "$ver" "$desc" >"$stage/.PKGINFO"
    bsdtar --zstd -cf "$dir/$name-$ver-any.pkg.tar.zst" -C "$stage" .PKGINFO
}

make_release_dir() {
    release="$work/release"
    mkdir -p "$release"
    make_package kailos 1.0.0-1 "$release"
    make_package kailos-keyring 1.0.0-1 "$release"
}

# A `gh` that logs its calls and keeps the release assets in $FAKE_RELEASE.
make_fake_gh() {
    export FAKE_RELEASE="$work/fake-release" FAKE_LOG="$work/gh.log"
    mkdir -p "$work/bin"
    cat >"$work/bin/gh" <<'FAKE'
#!/usr/bin/env bash
set -euo pipefail
echo "$*" >>"$FAKE_LOG"
[[ "$1" == release ]] || exit 2
action="$2"
shift 3
clobber=0 pattern="" dir="" files=()
while (($#)); do
    case "$1" in
        --repo|--target|--title|--notes|--json|--jq) shift 2 ;;
        --pattern) pattern="$2"; shift 2 ;;
        --dir) dir="$2"; shift 2 ;;
        --clobber) clobber=1; shift ;;
        --*) shift ;;
        *) files+=("$1"); shift ;;
    esac
done
case "$action" in
    view)
        [[ -d "$FAKE_RELEASE" ]] || exit 1
        ls "$FAKE_RELEASE" ;;
    create) mkdir -p "$FAKE_RELEASE" ;;
    download) cp "$FAKE_RELEASE/$pattern" "$dir/" ;;
    upload)
        for f in "${files[@]}"; do
            if [[ -e "$FAKE_RELEASE/$(basename "$f")" && $clobber -eq 0 ]]; then exit 1; fi
            cp "$f" "$FAKE_RELEASE/"
            echo "UPLOADED $(basename "$f")" >>"$FAKE_LOG"
        done ;;
esac
FAKE
    chmod +x "$work/bin/gh"
    export PATH="$work/bin:$PATH" GITHUB_REPOSITORY=example/repo
}

# Names uploaded so far, in order.
uploaded() {
    sed -n 's/^UPLOADED //p' "$FAKE_LOG"
}

# verifies: SPEC-0003/AC-6
@test "sign produces signed packages and a signed database that verify with the public key" {
    run "$publish" sign "$release" "$work/out"
    assert_success
    local f
    for f in kailos-1.0.0-1-any.pkg.tar.zst kailos-keyring-1.0.0-1-any.pkg.tar.zst kailos.db kailos.files; do
        [[ -s "$work/out/$f" && -s "$work/out/$f.sig" ]] || fail "missing $f or its signature"
        GNUPGHOME="$ci" gpg --batch --quiet --import "$KAILOS_KEYRING_DIR/kailos.gpg" 2>/dev/null
        GNUPGHOME="$ci" gpg --batch --verify "$work/out/$f.sig" "$work/out/$f" 2>/dev/null
    done
    [[ ! -e "$work/out/kailos.db.tar.zst" ]]
}

# verifies: SPEC-0003/AC-6
@test "sign leaves exactly the packages, the database and their signatures in the output directory" {
    run "$publish" sign "$release" "$work/out"
    assert_success
    run ls -A "$work/out"
    assert_output "$(printf '%s\n' kailos-1.0.0-1-any.pkg.tar.zst kailos-1.0.0-1-any.pkg.tar.zst.sig \
        kailos-keyring-1.0.0-1-any.pkg.tar.zst kailos-keyring-1.0.0-1-any.pkg.tar.zst.sig \
        kailos.db kailos.db.sig kailos.files kailos.files.sig)"
    [[ ! -L "$work/out/kailos.db" && ! -L "$work/out/kailos.files" ]]
}

# verifies: SPEC-0003/AC-6
@test "the Arch image is pinned by digest" {
    run grep -E '^readonly ARCH_IMAGE=docker\.io/library/archlinux@sha256:[0-9a-f]{64}$' "$publish"
    assert_success
}

# verifies: SPEC-0003/AC-6
@test "sign leaves no key material nor GNUPGHOME behind" {
    run "$publish" sign "$release" "$work/out"
    assert_success
    [[ -z "$(ls -A "$TMPDIR")" ]] || fail "temporary directories left: $(ls -A "$TMPDIR")"
    refute_output --partial "BEGIN PGP"
}

# verifies: SPEC-0003/AC-10
@test "sign refuses a secret primary key" {
    RELEASE_SIGNING_SUBKEY="$(GNUPGHOME="$offline" gpg --batch --armor --export-secret-keys 2>/dev/null)"
    run "$publish" sign "$release" "$work/out"
    assert_failure
    assert_output --partial "must be a stub"
    [[ ! -e "$work/out/kailos.db" ]]
}

# verifies: SPEC-0003/AC-6
@test "sign refuses a key that is not the one of kailos-trusted" {
    printf '%s:4:\n' "$(printf 'AB%.0s' {1..20})" >"$KAILOS_KEYRING_DIR/kailos-trusted"
    run "$publish" sign "$release" "$work/out"
    assert_failure
    assert_output --partial "differs from the expected"
}

# verifies: SPEC-0003/AC-6
@test "sign refuses a committed public key that does not certify the signing subkey" {
    local other
    new_home other
    GNUPGHOME="$other" gpg --batch --quiet --pinentry-mode loopback --passphrase '' \
        --quick-generate-key "kailOS release signing" ed25519 cert never 2>/dev/null
    GNUPGHOME="$other" gpg --batch --export >"$KAILOS_KEYRING_DIR/kailos.gpg" 2>/dev/null
    run "$publish" sign "$release" "$work/out"
    assert_failure
    assert_output --partial "bad signature"
}

# verifies: SPEC-0003/AC-6
@test "sign refuses an empty secret, a signature in the input and a stray file" {
    RELEASE_SIGNING_SUBKEY="" run "$publish" sign "$release" "$work/out"
    assert_failure
    assert_output --partial "RELEASE_SIGNING_SUBKEY is empty"
    touch "$release/kailos-1.0.0-1-any.pkg.tar.zst.sig"
    run "$publish" sign "$release" "$work/out2"
    assert_failure
    assert_output --partial "unexpected entry"
}

# verifies: SPEC-0003/AC-6
@test "upload creates the release, sends packages first and the database last" {
    "$publish" sign "$release" "$work/out"
    run "$publish" upload "$work/out"
    assert_success
    run uploaded
    assert_line --index 0 --regexp '\.pkg\.tar\.zst(\.sig)?$'
    assert_line --index 3 --regexp '\.pkg\.tar\.zst\.sig$'
    assert_line --index 4 'kailos.files'
    assert_line --index 5 'kailos.files.sig'
    assert_line --index 6 'kailos.db'
    assert_line --index 7 'kailos.db.sig'
    grep -q -- '--prerelease' "$FAKE_LOG"
}

# verifies: SPEC-0003/AC-6
@test "a publication started again after an interruption succeeds" {
    "$publish" sign "$release" "$work/out"
    "$publish" upload "$work/out"
    # The job signs again: same packages, new signatures.
    sleep 1.1
    "$publish" sign "$release" "$work/again"
    run cmp "$work/out/kailos-1.0.0-1-any.pkg.tar.zst.sig" "$work/again/kailos-1.0.0-1-any.pkg.tar.zst.sig"
    assert_failure
    : >"$FAKE_LOG"
    run "$publish" upload "$work/again"
    assert_success
    run uploaded
    refute_line --regexp '\.pkg\.tar\.zst$'
    assert_line --index 0 --regexp '\.pkg\.tar\.zst\.sig$'
    assert_line --partial 'kailos.db.sig'
    run cmp "$work/again/kailos-1.0.0-1-any.pkg.tar.zst.sig" "$FAKE_RELEASE/kailos-1.0.0-1-any.pkg.tar.zst.sig"
    assert_success
}

# verifies: SPEC-0003/AC-6
@test "upload refuses to replace a published package with different content" {
    "$publish" sign "$release" "$work/out"
    "$publish" upload "$work/out"
    printf 'tampered' >>"$work/out/kailos-1.0.0-1-any.pkg.tar.zst"
    : >"$FAKE_LOG"
    run "$publish" upload "$work/out"
    assert_failure
    assert_output --partial "refusing to overwrite"
    [[ -z "$(uploaded)" ]]
}

# A repo-add stand-in: script body $2 runs in the database directory with the
# arguments of repo-add; the real one is $real_repo_add. Used as KAILOS_REPO_ADD.
hook() {
    mkdir -p "$work/hooks"
    printf '#!/usr/bin/env bash\nset -euo pipefail\nreal=%q\n%s\n' "$real_repo_add" "$2" >"$work/hooks/$1"
    chmod +x "$work/hooks/$1"
    export KAILOS_REPO_ADD="$work/hooks/$1"
}

# verifies: SPEC-0003/AC-6
@test "sign never signs a database returned as a symbolic link" {
    printf 'not for upload' >"$work/secret"
    hook symlink '"$real" "$@"; rm kailos.db.tar.zst; ln -s '"$work/secret"' kailos.db.tar.zst'
    run "$publish" sign "$release" "$work/out"
    assert_failure
    assert_output --partial "is not a regular file"
    [[ ! -e "$work/out/kailos.db" && ! -e "$work/out/kailos.db.sig" ]]
}

# verifies: SPEC-0003/AC-6
@test "sign refuses a stray file in the directory of the container" {
    hook stray '"$real" "$@"; touch extra'
    run "$publish" sign "$release" "$work/out"
    assert_failure
    assert_output --partial "did not leave exactly"
}

# verifies: SPEC-0003/AC-6
@test "sign refuses a package that appears next to the release packages" {
    hook drop 'cp "$2" "$(dirname "$2")/evil-1-any.pkg.tar.zst"; "$real" "$@"'
    run "$publish" sign "$release" "$work/out"
    assert_failure
    assert_output --partial "evil-1-any.pkg.tar.zst has no signature"
}

# verifies: SPEC-0003/AC-6
@test "sign refuses a database that lists another content for a package" {
    mkdir -p "$work/other"
    make_package kailos-keyring 1.0.0-1 "$work/other" "another content"
    hook swap 'db="$1"; shift; t="$(mktemp -d)"; for p; do cp "$p" "$t/"; done
cp '"$work/other"'/kailos-keyring-1.0.0-1-any.pkg.tar.zst "$t/"
"$real" "$db" "$t"/*.pkg.tar.zst'
    run "$publish" sign "$release" "$work/out"
    assert_failure
    assert_output --partial "does not list exactly the packages"
}

# verifies: SPEC-0003/AC-6
@test "sign refuses a database that misses a package" {
    hook partial '"$real" "$1" "$2"'
    run "$publish" sign "$release" "$work/out"
    assert_failure
    assert_output --partial "does not list exactly the packages"
}

# verifies: SPEC-0003/AC-6
@test "the signing subkey is out of the environment of repo-add" {
    hook env '[[ -z "${RELEASE_SIGNING_SUBKEY:-}" ]] || { echo "key in the environment" >&2; exit 1; }
"$real" "$@"'
    run "$publish" sign "$release" "$work/out"
    assert_success
}

# A podman that logs its calls and runs the repo-add command on the host, with
# the volumes replaced by their host directories.
make_fake_podman() {
    export FAKE_PODMAN_LOG="$work/podman.log"
    cat >"$work/bin/podman" <<'FAKE'
#!/usr/bin/env bash
set -euo pipefail
echo "$* GNUPGHOME=${GNUPGHOME:-unset}" >>"$FAKE_PODMAN_LOG"
[[ "$1" == run ]] || exit 0
vols=() script="${*: -1}"
while (($#)); do
    case "$1" in --volume) vols+=("$2"); shift 2 ;; *) shift ;; esac
done
for v in "${vols[@]}"; do
    host="${v%%:*}" rest="${v#*:}"
    script="${script//${rest%%:*}/$host}"
done
for v in "${vols[@]}"; do [[ "$v" == *:/db ]] && cd "${v%%:*}"; done
bash -c "$script"
FAKE
    chmod +x "$work/bin/podman"
}

# verifies: SPEC-0003/AC-6
@test "the image is pulled before the key exists, and repo-add runs without network, with read-only packages" {
    make_fake_podman
    unset KAILOS_REPO_ADD
    run "$publish" sign "$release" "$work/out"
    assert_success
    run head -n 1 "$FAKE_PODMAN_LOG"
    assert_output --regexp '^pull --quiet docker\.io/library/archlinux@sha256:[0-9a-f]{64} GNUPGHOME=unset$'
    run grep '^run ' "$FAKE_PODMAN_LOG"
    assert_output --partial "--network none"
    assert_output --partial "--cap-drop all"
    assert_output --partial "--pull=never"
    assert_output --partial ":/pkgs:ro"
    assert_output --partial ":/db "
}

# A gpg that answers --verify with the status lines of $FAKE_VERIFY and
# delegates everything else to the real one.
make_fake_gpg() {
    mkdir -p "$work/gpgbin"
    cat >"$work/gpgbin/gpg" <<FAKE
#!/usr/bin/env bash
if [[ " \$* " == *" --verify "* ]]; then
    case "\$FAKE_VERIFY" in
        validsig-only) echo "[GNUPG:] VALIDSIG A 2026-01-01 1 0 4 0 22 8 00 \$(cut -d: -f1 "$KAILOS_KEYRING_DIR/kailos-trusted")" ;;
        other-primary)
            echo "[GNUPG:] GOODSIG A kailOS"
            echo "[GNUPG:] VALIDSIG A 2026-01-01 1 0 4 0 22 8 00 $(printf 'AB%.0s' {1..20})" ;;
    esac
    exit 0
fi
exec "$real_gpg" "\$@"
FAKE
    chmod +x "$work/gpgbin/gpg"
    export PATH="$work/gpgbin:$PATH"
}

# verifies: SPEC-0003/AC-6
@test "sign refuses a signature without GOODSIG, even when gpg exits 0" {
    make_fake_gpg
    FAKE_VERIFY=validsig-only run "$publish" sign "$release" "$work/out"
    assert_failure
    assert_output --partial "no good signature"
}

# verifies: SPEC-0003/AC-6
@test "sign refuses a good signature made under another primary key" {
    make_fake_gpg
    FAKE_VERIFY=other-primary run "$publish" sign "$release" "$work/out"
    assert_failure
    assert_output --partial "is not signed under the primary key of kailos-trusted"
}

# verifies: SPEC-0003/AC-6
@test "sign refuses a secret with two usable subkeys: the oldest one is never used" {
    GNUPGHOME="$offline" gpg --batch --quiet --pinentry-mode loopback --passphrase '' \
        --quick-add-key "$(awk -F: '{print $1}' "$KAILOS_KEYRING_DIR/kailos-trusted")" ed25519 sign 1y 2>/dev/null
    RELEASE_SIGNING_SUBKEY="$(GNUPGHOME="$offline" gpg --batch --armor --export-secret-subkeys 2>/dev/null)"
    run "$publish" sign "$release" "$work/out"
    assert_failure
    assert_output --partial "2 usable signing subkeys"
}

# Signed output directory $work/out, ready for `upload`.
signed_out() {
    "$publish" sign "$release" "$work/out"
}

# verifies: SPEC-0003/AC-6
@test "upload refuses a link, a stray file and a package without signature, and sends nothing" {
    signed_out
    ln -s "$work/out/kailos.db" "$work/out/link"
    run "$publish" upload "$work/out"
    assert_failure
    assert_output --partial "link in "
    rm "$work/out/link"
    touch "$work/out/notes.txt"
    run "$publish" upload "$work/out"
    assert_failure
    assert_output --partial "unexpected entry"
    rm "$work/out/notes.txt"
    rm "$work/out/kailos-1.0.0-1-any.pkg.tar.zst.sig"
    run "$publish" upload "$work/out"
    assert_failure
    assert_output --partial "has no signature"
    [[ ! -e "$FAKE_LOG" ]]
}

# verifies: SPEC-0003/AC-6
@test "upload refuses a link in place of a database file" {
    signed_out
    mv "$work/out/kailos.db" "$work/kailos.db.real"
    ln -s "$work/kailos.db.real" "$work/out/kailos.db"
    run "$publish" upload "$work/out"
    assert_failure
    assert_output --partial "kailos.db in"
    [[ ! -e "$FAKE_LOG" ]]
}
