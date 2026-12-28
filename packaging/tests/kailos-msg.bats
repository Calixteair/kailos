#!/usr/bin/env bats
# SPEC-0007 AC-1, AC-2: the locale files ship in the package, and the XDG
# override is ignored as root. Runs only in the test container (uid 0).

setup_file() {
    load helper
    bootstrap_trust
    reset_packages
    pm -Sy kailos
}

setup() {
    load helper
    locale_dir=/usr/share/kailos/locale
    # First message id of the English catalogue.
    id="$(grep -m1 -oE '^[a-z][a-z0-9-]*' "$locale_dir/en/cli.ftl")"
}

# verifies: SPEC-0007/AC-1
@test "locale files are installed under /usr/share/kailos/locale for en and fr" {
    local lang
    for lang in en fr; do
        run bash -c "ls $locale_dir/$lang/*.ftl"
        assert_success
        run stat -c %a "$locale_dir/$lang/cli.ftl"
        assert_output 644
    done
}

# verifies: SPEC-0007/AC-2
@test "the XDG locale override is ignored as root" {
    [[ "$(id -u)" == 0 ]]
    local home="$BATS_TEST_TMPDIR/home"
    mkdir -p "$home/.local/share/kailos/locale/en"
    printf '%s = OVERRIDE-SHOULD-NOT-APPEAR\n' "$id" >"$home/.local/share/kailos/locale/en/cli.ftl"
    run env HOME="$home" XDG_DATA_HOME="$home/.local/share" KAILOS_LANG=en kailos msg "$id"
    assert_success
    refute_output --partial OVERRIDE-SHOULD-NOT-APPEAR
    refute_output "$id"
}

# verifies: SPEC-0007/AC-2
@test "KAILOS_LANG=fr selects French text" {
    run env KAILOS_LANG=en kailos msg "$id"
    assert_success
    local english="$output"
    run env KAILOS_LANG=fr kailos msg "$id"
    assert_success
    refute_output "$english"
}
