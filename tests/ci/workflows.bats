#!/usr/bin/env bats
# SPEC-0001 AC-6: workflows run on forks without any secret.
# SPEC-0003 AC-6: the single exception is release.yml (stage 4), triggered by a
# tag, whose signing subkey is confined to the job of the `release` environment.

setup() {
    load ../test_helper
    wf="$REPO_ROOT/.github/workflows"
    ci="$wf/ci.yml"
    release="$wf/release.yml"
}

# Workflow $1 without comments.
strip_comments() {
    sed 's/[[:space:]]*#.*$//' "$1"
}

# Body of job $2 (lines under `  <job>:`) of workflow $1, comments removed.
job_block() {
    strip_comments "$1" | awk -v job="$2" '
        $0 == "  " job ":" { p = 1; next }
        p && /^  [A-Za-z0-9_-]+:[[:space:]]*$/ { p = 0 }
        p && /^[^[:space:]]/ { p = 0 }
        p { print }'
}

# Names of the jobs of workflow $1.
job_names() {
    strip_comments "$1" | awk '/^jobs:/ { p = 1; next } p && /^  [A-Za-z0-9_-]+:[[:space:]]*$/ { gsub(/[ :]/, ""); print }'
}

# Every workflow except release.yml.
other_workflows() {
    local f
    for f in "$wf"/*.yml; do
        [[ "$f" == "$release" ]] || printf '%s\n' "$f"
    done
}

# verifies: SPEC-0001/AC-6
@test "at least one workflow exists" {
    compgen -G "$wf/*.yml" >/dev/null
}

# verifies: SPEC-0001/AC-6
@test "no workflow uses pull_request_target" {
    local f
    for f in "$wf"/*.yml; do
        run bash -c "sed 's/[[:space:]]*#.*\$//' '$f' | grep -n 'pull_request_target'"
        assert_failure || fail "pull_request_target in $f"
    done
}

# verifies: SPEC-0001/AC-6, SPEC-0003/AC-6
@test "no workflow but release.yml references secrets in any form" {
    local f
    while IFS= read -r f; do
        run bash -c "sed 's/[[:space:]]*#.*\$//' '$f' | grep -nw 'secrets'"
        assert_failure || fail "secret reference in $f"
    done < <(other_workflows)
}

# verifies: SPEC-0001/AC-6
@test "top-level permissions are read scopes only and include contents: read" {
    local f block line
    for f in "$wf"/*.yml; do
        block="$(strip_comments "$f" | awk '/^permissions:/{p=1;next} p&&/^[^[:space:]]/{p=0} p&&NF{print}')"
        [[ "$block" == *$'  contents: read'* || "$block" == '  contents: read' ]] \
            || fail "$f: permissions lack 'contents: read': $block"
        while IFS= read -r line; do
            [[ "$line" =~ ^[[:space:]]{2}[a-z-]+:[[:space:]]read$ ]] \
                || fail "$f: permission is not a plain '<scope>: read': $line"
        done <<<"$block"
    done
}

# verifies: SPEC-0001/AC-6, SPEC-0003/AC-6
@test "no job-level permissions block but in release.yml" {
    local f
    while IFS= read -r f; do
        run bash -c "sed 's/[[:space:]]*#.*\$//' '$f' | grep -nE '^[[:space:]]+permissions:'"
        assert_failure || fail "job-level permissions in $f"
    done < <(other_workflows)
}

# verifies: SPEC-0001/AC-6, SPEC-0003/AC-6
@test "no write permission anywhere but release.yml" {
    local f
    while IFS= read -r f; do
        run bash -c "sed 's/[[:space:]]*#.*\$//' '$f' | grep -nE ':[[:space:]]*write(-all)?[[:space:]]*\$'"
        assert_failure || fail "write permission in $f"
    done < <(other_workflows)
}

# verifies: SPEC-0001/AC-6
@test "every action is pinned to a 40-hex commit SHA" {
    local f line
    for f in "$wf"/*.yml; do
        while IFS= read -r line; do
            [[ "$line" =~ uses:[[:space:]]*[^@[:space:]]+@[0-9a-f]{40}$ ]] \
                || fail "unpinned action in $f: $line"
        done < <(strip_comments "$f" | grep -E '^[[:space:]-]*uses:' || true)
    done
}

# verifies: SPEC-0001/AC-6
@test "every checkout sets persist-credentials: false" {
    local f n_checkout n_ok
    for f in "$wf"/*.yml; do
        n_checkout="$(strip_comments "$f" | grep -cE 'uses:[[:space:]]*actions/checkout@' || true)"
        n_ok="$(strip_comments "$f" | grep -cE '^[[:space:]]+persist-credentials:[[:space:]]*false$' || true)"
        [[ "$n_checkout" -eq "$n_ok" ]] || fail "$f: $n_checkout checkouts, $n_ok with persist-credentials: false"
    done
}

# verifies: SPEC-0001/AC-6
@test "ci.yml triggers on pull_request" {
    run bash -c "sed 's/[[:space:]]*#.*\$//' '$ci' | grep -E '^  pull_request:'"
    assert_success
}

# verifies: SPEC-0001/AC-6
@test "ci.yml checks out the full history" {
    run grep -E '^\s+fetch-depth: 0' "$ci"
    assert_success
}

# verifies: SPEC-0001/AC-6
@test "ci.yml runs just ci-local" {
    run grep -E '^\s+run: just ci-local\s*$' "$ci"
    assert_success
}

# verifies: SPEC-0003/AC-6
@test "release.yml triggers on version tags only" {
    run bash -c "sed 's/[[:space:]]*#.*\$//' '$release' | awk '/^on:/{p=1} p&&/^permissions:/{exit} p{print}' | grep -v '^\$'"
    assert_success
    assert_output "$(printf "on:\n  push:\n    tags: ['v*']")"
}

# verifies: SPEC-0003/AC-6
@test "release.yml only allows a write scope at job level: contents, in the release environment job" {
    local job block writes=0
    run bash -c "sed 's/[[:space:]]*#.*\$//' '$release' | grep -cE ':[[:space:]]*write(-all)?[[:space:]]*\$'"
    assert_output 1
    for job in $(job_names "$release"); do
        block="$(job_block "$release" "$job")"
        if grep -qE '^    permissions:' <<<"$block"; then
            writes=$((writes + 1))
            [[ "$(awk '/^    permissions:/{p=1;next} p&&/^    [^ ]/{p=0} p{print}' <<<"$block")" == '      contents: write' ]] \
                || fail "job $job: permissions are not exactly 'contents: write'"
            grep -qxE '    environment: release' <<<"$block" || fail "job $job writes outside the release environment"
        fi
    done
    [[ "$writes" -eq 1 ]]
}

# verifies: SPEC-0003/AC-6
@test "the signing secret is referenced once, in the env of a step of the release environment job" {
    local job block
    run bash -c "sed 's/[[:space:]]*#.*\$//' '$release' | grep -ow 'secrets' | wc -l"
    assert_output 1
    run bash -c "sed 's/[[:space:]]*#.*\$//' '$release' | grep -c 'secrets\.'"
    assert_output 1
    run bash -c "sed 's/[[:space:]]*#.*\$//' '$release' | grep -E '^ +RELEASE_SIGNING_SUBKEY: \\$\\{\\{ secrets\\.RELEASE_SIGNING_SUBKEY \\}\\}\$'"
    assert_success
    for job in $(job_names "$release"); do
        block="$(job_block "$release" "$job")"
        if grep -q 'secrets\.' <<<"$block"; then
            grep -qxE '    environment: release' <<<"$block" || fail "job $job reads the secret outside the release environment"
        fi
    done
    [[ "$(job_block "$release" build)" != *environment:* ]]
}

# verifies: SPEC-0003/AC-6
@test "release.yml sets no env at workflow or job level" {
    run bash -c "sed 's/[[:space:]]*#.*\$//' '$release' | grep -nE '^( {0}| {4})env:'"
    assert_failure
}

# verifies: SPEC-0003/AC-6
@test "the publish job is exactly the reviewed list of steps" {
    local expected
    expected="$(cat <<'JOB'
    needs: build
    runs-on: ubuntu-24.04
    timeout-minutes: 30
    environment: release
    permissions:
      contents: write
    steps:
      - uses: actions/checkout@<sha>
        with:
          persist-credentials: false

      - name: Download the packages
        uses: actions/download-artifact@<sha>
        with:
          name: release-packages
          path: out/release

      - name: Sign the packages and the repository database
        env:
          RELEASE_SIGNING_SUBKEY: ${{ secrets.RELEASE_SIGNING_SUBKEY }}
        run: tools/pkg/publish.sh sign out/release out/publish

      - name: Upload to the repo release
        env:
          GH_TOKEN: ${{ github.token }}
        run: tools/pkg/publish.sh upload out/publish
JOB
)"
    run bash -c "$(declare -f strip_comments job_block); job_block '$release' publish | sed -E 's/(uses: [^@]+)@[0-9a-f]{40}/\1@<sha>/' | cat -s"
    assert_success
    [[ "$output" == "$expected" ]] || fail "the publish job changed: review the secret and token exposure, then update this test"
}

# verifies: SPEC-0003/AC-6
@test "release.yml builds before publishing and never cancels a publication" {
    run job_block "$release" publish
    assert_line '    needs: build'
    run bash -c "sed 's/[[:space:]]*#.*\$//' '$release' | grep -E '^  cancel-in-progress: false\$'"
    assert_success
    run bash -c "sed 's/[[:space:]]*#.*\$//' '$release' | grep -E 'timeout-minutes:' | wc -l"
    assert_output 2
}

# verifies: SPEC-0003/AC-6
@test "release.yml has no expression inside a run block" {
    local out
    out="$(strip_comments "$release" | awk '
        /^[[:space:]]+run:[[:space:]]*[|>][-+]?[[:space:]]*$/ { match($0, /^ */); ind=RLENGTH; inrun=1; next }
        inrun && NF && match($0, /^ */) && RLENGTH <= ind { inrun=0 }
        /^[[:space:]]+run:/ && !inrun { if (index($0, "${{")) print NR ": " $0; next }
        inrun && index($0, "${{") { print NR ": " $0 }')"
    [[ -z "$out" ]] || fail "expression in run: $out"
}

# verifies: SPEC-0003/AC-6
@test "the repository token is given to the upload step only, never to the signing step" {
    local step
    step="$(strip_comments "$release" | awk '/^      - /{ if (name ~ /Sign/) print block; name=$0; block=""; next } { block = block $0 "\n" } END { if (name ~ /Sign/) print block }')"
    [[ "$step" == *RELEASE_SIGNING_SUBKEY* ]]
    [[ "$step" != *github.token* && "$step" != *GH_TOKEN* ]]
}

# verifies: SPEC-0003/AC-7
@test "packages.yml tests packages only through just, in the container, with no secret" {
    local pk="$wf/packages.yml"
    run bash -c "sed 's/[[:space:]]*#.*\$//' '$pk' | grep -E '^\s+run: just package-test\s*\$'"
    assert_success
    run bash -c "sed 's/[[:space:]]*#.*\$//' '$pk' | grep -E '\b(pacman|pacman-key|makepkg|bats)\b'"
    assert_failure
}

# verifies: SPEC-0003/AC-1
@test "packages.yml builds with just packages and is path-filtered on its own inputs" {
    local pk="$wf/packages.yml" p
    run bash -c "sed 's/[[:space:]]*#.*\$//' '$pk' | grep -E '^\s+run: just packages\s*\$'"
    assert_success
    for p in "'packaging/**'" "'installer/**'" "'tools/pkg/**'" "'tools/dev/**'" "'justfile'" "'Cargo.lock'" "'.github/workflows/packages.yml'"; do
        run bash -c "sed 's/[[:space:]]*#.*\$//' '$pk' | grep -cF -- \"- $p\""
        assert_output 2
    done
}
