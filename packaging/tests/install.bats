#!/usr/bin/env bats
# SPEC-0003 AC-3 (installed repository), AC-4, AC-8: install from the signed
# repository with the real pacman. Runs only in the test container.

setup_file() {
    load helper
    bootstrap_trust
    reset_packages
}

setup() {
    load helper
}

# verifies: SPEC-0003/AC-4
@test "pacman installs kailos and kailos-keyring from the signed repository" {
    run pm -Sy kailos kailos-keyring
    assert_success
    run pacman -Q kailos kailos-keyring
    assert_success
}

# verifies: SPEC-0003/AC-4
@test "installed files stay under the four allowed trees" {
    run pm -Sy kailos kailos-keyring
    run bash -c "pacman -Ql kailos kailos-keyring | awk '{ print \$2 }'"
    assert_success
    local path
    while IFS= read -r path; do
        case "$path" in
            /usr/bin/* | /usr/share/kailos/* | /etc/kailos/* | /usr/share/pacman/keyrings/*) ;;
            /usr/ | /usr/share/ | /usr/share/pacman/ | /etc/) ;;  # parents created by the package
            *) fail "unexpected path: $path" ;;
        esac
    done <<<"$output"
}

# verifies: SPEC-0003/AC-4
@test "kailos installs its binary, empty /etc/kailos and the licences" {
    run pm -Sy kailos
    [ -x /usr/bin/kailos ]
    [ -d /etc/kailos ] && [ -z "$(ls -A /etc/kailos)" ]
    [ -f /usr/share/kailos/licenses/LICENSE-MIT ]
    [ -f /usr/share/kailos/licenses/LICENSE-APACHE ]
}

# verifies: SPEC-0003/AC-4
@test "kailos-keyring ships the three files pacman-key --populate expects" {
    run pm -Sy kailos-keyring
    local d=/usr/share/pacman/keyrings
    [ -s "$d/kailos.gpg" ] && [ -s "$d/kailos-trusted" ] && [ -f "$d/kailos-revoked" ]
    run pacman-key --populate kailos
    assert_success
}

# verifies: SPEC-0003/AC-8
@test "the installed kailos prints only its name and version" {
    run pm -Sy kailos
    local version
    version="$(pacman -Q kailos | awk '{ print $2 }')"
    run /usr/bin/kailos --version
    assert_success
    assert_output "kailos ${version%-*}"
}

# verifies: SPEC-0003/AC-4
@test "pacman -Qk finds every installed file intact" {
    run pm -Sy kailos kailos-keyring
    run pacman -Qk kailos kailos-keyring
    assert_success
    assert_output --partial "0 missing files"
}
