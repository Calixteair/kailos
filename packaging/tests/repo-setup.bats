#!/usr/bin/env bats
# SPEC-0003 AC-3: installer/repo-setup.sh adds the [kailos] repository with
# exactly one Include line and SigLevel = Required, and changes nothing else.
# Runs only in the test container (see helper.bash).

setup() {
    load helper
    script="$INSTALLER/repo-setup.sh"
    root="$BATS_TEST_TMPDIR/root"
    mkdir -p "$root/etc/pacman.d"
    conf="$root/etc/pacman.conf"
    printf 'Server = file:///mirror\n' >"$root/etc/pacman.d/mirrorlist"
    printf '[options]\nArchitecture = auto\nSigLevel = Required\n\n[core]\nInclude = /etc/pacman.d/mirrorlist\n' >"$conf"
    include='Include = /etc/pacman.d/kailos.conf'
}

# Number of lines of file $1 that include the kailos repository file.
include_count() { grep -Ec '^[[:space:]]*Include[[:space:]]*=[[:space:]]*/etc/pacman\.d/kailos\.conf' "$1"; }

# verifies: SPEC-0003/AC-3
@test "the real setup, run twice, leaves one Include line and a Required repository" {
    run "$script" --server file:///repo
    assert_success
    run "$script" --server file:///repo
    assert_success
    [ "$(include_count /etc/pacman.conf)" -eq 1 ]
    run cat /etc/pacman.d/kailos.conf
    assert_output $'[kailos]\nSigLevel = Required TrustedOnly\nServer = file:///repo'
}

# verifies: SPEC-0003/AC-3
@test "pacman.conf only gains the Include line, however many times it runs" {
    local before
    before="$(<"$conf")"
    run "$script" --root "$root" --server file:///repo
    assert_success
    "$script" --root "$root" --server file:///repo
    [ "$(<"$conf")" == "$before"$'\n'"$include" ]
}

# verifies: SPEC-0003/AC-3
@test "success prints nothing" {
    run "$script" --root "$root"
    assert_success
    assert_output ""
}

# verifies: SPEC-0003/AC-3
@test "a pacman.conf without final newline stays well formed" {
    printf '[options]\nArchitecture = auto\nSigLevel = Required' >"$conf"
    run "$script" --root "$root"
    assert_success
    [ "$(<"$conf")" == $'[options]\nArchitecture = auto\nSigLevel = Required\n'"$include" ]
    [ "$(tail -c1 "$conf" | od -An -c | tr -d ' ')" == '\n' ]
}

# verifies: SPEC-0003/AC-3
@test "an Include line already there, with other spacing, is respected" {
    printf '[options]\nArchitecture = auto\nInclude=/etc/pacman.d/kailos.conf   \n' >"$conf"
    local before
    before="$(<"$conf")"
    run "$script" --root "$root"
    assert_success
    [ "$(<"$conf")" == "$before" ]
}

# verifies: SPEC-0003/AC-3
@test "a commented Include line does not count" {
    printf '[options]\nArchitecture = auto\n#%s\n' "$include" >"$conf"
    run "$script" --root "$root"
    assert_success
    [ "$(include_count "$conf")" -eq 1 ]
    run grep -c "^$include\$" "$conf"
    assert_output 1
}

# verifies: SPEC-0003/AC-3
@test "pacman.conf keeps its mode and ownership" {
    chmod 640 "$conf"
    chown 4242:4343 "$conf"
    run "$script" --root "$root"
    assert_success
    run stat -c '%a %u:%g' "$conf"
    assert_output "640 4242:4343"
}

# verifies: SPEC-0003/AC-3
@test "a symlinked pacman.conf stays a symlink" {
    mv "$conf" "$root/etc/pacman.real"
    ln -s pacman.real "$conf"
    run "$script" --root "$root"
    assert_success
    [ -L "$conf" ]
    [ "$(include_count "$root/etc/pacman.real")" -eq 1 ]
}

# verifies: SPEC-0003/AC-3
@test "the repository file is root-owned, 0644, signed Required and replaced on a new server" {
    run "$script" --root "$root" --server https://example.invalid/a
    assert_success
    run "$script" --root "$root" --server https://example.invalid/b
    assert_success
    local repo_conf="$root/etc/pacman.d/kailos.conf"
    run stat -c '%a %u:%g' "$repo_conf"
    assert_output "644 0:0"
    [ "$(<"$repo_conf")" == $'[kailos]\nSigLevel = Required TrustedOnly\nServer = https://example.invalid/b' ]
}

# verifies: SPEC-0003/AC-3
@test "the default server is the GitHub release named repo" {
    run "$script" --root "$root"
    assert_success
    run grep '^Server' "$root/etc/pacman.d/kailos.conf"
    assert_output 'Server = https://github.com/Calixteair/kailos/releases/download/repo'
}

# verifies: SPEC-0003/AC-3
@test "SigLevel cannot be weakened: there is no option for it" {
    run "$script" --root "$root" --siglevel Never
    assert_failure
    assert_output "repo-setup: --siglevel: unknown option"
    [ ! -e "$root/etc/pacman.d/kailos.conf" ]
}

# verifies: SPEC-0003/AC-3
@test "a server URL with whitespace, a newline or no scheme is refused and nothing is written" {
    local bad
    for bad in "https://x y" $'https://x\nSigLevel = Never' $'https://x\t' "" "not-a-url" "https://"; do
        run "$script" --root "$root" --server "$bad"
        assert_failure
        assert_output --partial "repo-setup: --server:"
    done
    [ ! -e "$root/etc/pacman.d/kailos.conf" ]
    [ "$(include_count "$conf")" -eq 0 ]
}

# verifies: SPEC-0003/AC-3
@test "a missing pacman.conf is an error and nothing is written" {
    rm "$conf"
    run "$script" --root "$root"
    assert_failure
    assert_output "repo-setup: $conf: not found"
    [ ! -e "$root/etc/pacman.d/kailos.conf" ]
}

# verifies: SPEC-0003/AC-3
@test "an option without its value is an error" {
    run "$script" --server
    assert_failure
    assert_output "repo-setup: --server: missing value"
}

# The tree of $root as a sorted list of paths, to see what a run leaves behind.
tree_of() { (cd "$root" && find . | sort); }

# Effective SigLevel directive of the kailos repository in $root.
effective_siglevel() { pacman-conf --config /etc/pacman.conf --sysroot "$root" --repo kailos SigLevel; }

# verifies: SPEC-0003/AC-3
@test "the effective SigLevel is Required TrustedOnly under a global Optional TrustAll" {
    sed -i 's/^SigLevel.*/SigLevel = Optional TrustAll/' "$conf"
    run "$script" --root "$root" --server file:///repo
    assert_success
    run effective_siglevel
    assert_output $'PackageRequired\nPackageTrustedOnly\nDatabaseRequired\nDatabaseTrustedOnly'
}

# verifies: SPEC-0003/AC-3
@test "a [kailos] section already in pacman.conf is refused and nothing is written" {
    printf '[kailos]\nSigLevel = Never\nServer = file:///evil\n' >>"$conf"
    local before tree
    before="$(<"$conf")"
    tree="$(tree_of)"
    run "$script" --root "$root"
    assert_failure
    assert_output "repo-setup: $conf: a [kailos] repository is already defined outside /etc/pacman.d/kailos.conf"
    [ "$(<"$conf")" == "$before" ]
    [ "$(tree_of)" == "$tree" ]
}

# verifies: SPEC-0003/AC-3
@test "a [kailos] section in another included file is refused" {
    printf '[kailos]\nSigLevel = Never\nServer = file:///evil\n' >"$root/etc/pacman.d/other.conf"
    printf 'Include = /etc/pacman.d/other.conf\n' >>"$conf"
    run "$script" --root "$root"
    assert_failure
    assert_output --partial "already defined outside"
    [ ! -e "$root/etc/pacman.d/kailos.conf" ]
}

# verifies: SPEC-0003/AC-3
@test "an Include glob that already covers kailos.conf is refused and nothing is written" {
    local before
    printf 'Include = /etc/pacman.d/*.conf\n' >>"$conf"
    before="$(<"$conf")"
    run "$script" --root "$root"
    assert_failure
    assert_output --partial "already covers /etc/pacman.d/kailos.conf"
    [ "$(<"$conf")" == "$before" ]
    [ ! -e "$root/etc/pacman.d/kailos.conf" ]
}

# verifies: SPEC-0003/AC-3
@test "an Include glob matching an existing kailos.conf is refused" {
    "$script" --root "$root"
    printf 'Include = /etc/pacman.d/k*.conf\n' >>"$conf"
    run "$script" --root "$root"
    assert_failure
    assert_output --partial "already covers"
}

# verifies: SPEC-0003/AC-3
@test "a pacman.conf that includes kailos.conf twice is refused" {
    printf '%s\n%s\n' "$include" "$include" >>"$conf"
    run "$script" --root "$root"
    assert_failure
    assert_output --partial "is included 2 times"
}

# verifies: SPEC-0003/AC-3
@test "an idempotent second run stays a success with exactly one kailos repository" {
    run "$script" --root "$root"
    assert_success
    run "$script" --root "$root"
    assert_success
    run bash -c "pacman-conf --config /etc/pacman.conf --sysroot '$root' --repo-list | grep -cx kailos"
    assert_output 1
}

# Put a pacman-conf in front of the real one that lies about the SigLevel once
# the repository file exists, to reach the verification after the write.
lying_pacman_conf() {
    mkdir -p "$BATS_TEST_TMPDIR/bin"
    cat >"$BATS_TEST_TMPDIR/bin/pacman-conf" <<SHIM
#!/usr/bin/env bash
if [[ -e "$root/etc/pacman.d/kailos.conf" && "\$*" == *"SigLevel" ]]; then echo PackageNever; exit 0; fi
exec /usr/bin/pacman-conf "\$@"
SHIM
    chmod +x "$BATS_TEST_TMPDIR/bin/pacman-conf"
}

# verifies: SPEC-0003/AC-3
@test "when the effective result is wrong both files are restored" {
    local before tree
    before="$(<"$conf")"
    tree="$(tree_of)"
    lying_pacman_conf
    PATH="$BATS_TEST_TMPDIR/bin:$PATH" run "$script" --root "$root"
    assert_failure
    assert_output --partial "the effective [kailos] repository is not the expected one"
    assert_output --partial "changes rolled back"
    [ "$(<"$conf")" == "$before" ]
    [ "$(tree_of)" == "$tree" ]
}

# verifies: SPEC-0003/AC-3
@test "a rollback puts back the previous repository file" {
    "$script" --root "$root" --server https://example.invalid/a
    lying_pacman_conf
    PATH="$BATS_TEST_TMPDIR/bin:$PATH" run "$script" --root "$root" --server https://example.invalid/b
    assert_failure
    [ "$(<"$root/etc/pacman.d/kailos.conf")" == $'[kailos]\nSigLevel = Required TrustedOnly\nServer = https://example.invalid/a' ]
}

# verifies: SPEC-0003/AC-3
@test "a link planted at the old predictable temporary name is not followed" {
    local victim="$BATS_TEST_TMPDIR/victim"
    echo precious >"$victim"
    ln -s "$victim" "$root/etc/pacman.d/kailos.conf.kailos-new"
    ln -s "$victim" "$root/etc/pacman.conf.kailos-new"
    run "$script" --root "$root"
    assert_success
    [ "$(<"$victim")" == precious ]
}

# verifies: SPEC-0003/AC-3
@test "a symbolic link in place of kailos.conf is refused" {
    local victim="$BATS_TEST_TMPDIR/victim"
    echo precious >"$victim"
    ln -s "$victim" "$root/etc/pacman.d/kailos.conf"
    run "$script" --root "$root"
    assert_failure
    assert_output --partial "is a symbolic link"
    [ "$(<"$victim")" == precious ]
}

# verifies: SPEC-0003/AC-3
@test "a failed write leaves no temporary file and the files as they were" {
    local before tree
    before="$(<"$conf")"
    tree="$(tree_of)"
    mkdir -p "$BATS_TEST_TMPDIR/bin"
    printf '#!/usr/bin/env bash\nexit 1\n' >"$BATS_TEST_TMPDIR/bin/mv"
    chmod +x "$BATS_TEST_TMPDIR/bin/mv"
    PATH="$BATS_TEST_TMPDIR/bin:$PATH" run "$script" --root "$root"
    assert_failure
    [ "$(<"$conf")" == "$before" ]
    [ "$(tree_of)" == "$tree" ]
}

# verifies: SPEC-0003/AC-3
@test "a server URL with a dollar sign is refused" {
    # shellcheck disable=SC2016  # a literal dollar sign is the point
    run "$script" --root "$root" --server 'https://x/$repo'
    assert_failure
    assert_output --partial "repo-setup: --server:"
}
