#!/usr/bin/env bash
# Shared helpers for the kailOS bats suites. Load with: load ../test_helper

bats_load_library bats-support
bats_load_library bats-assert

# Absolute path of the repository under test.
REPO_ROOT="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)"
export REPO_ROOT

# Skip the test unless it runs inside the kailos-dev container (it needs the
# pinned toolchain and the check tools, which only the image provides).
require_container() {
    if [[ "${KAILOS_DEV_CONTAINER:-}" != 1 ]]; then
        skip "needs the kailos-dev container (run: just test)"
    fi
}

# Give git an identity and a default branch, independent of the host config.
git_identity() {
    export GIT_AUTHOR_NAME="Test" GIT_AUTHOR_EMAIL="test@example.invalid"
    export GIT_COMMITTER_NAME="Test" GIT_COMMITTER_EMAIL="test@example.invalid"
    export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null
    export GIT_CONFIG_COUNT=2
    export GIT_CONFIG_KEY_0=init.defaultBranch GIT_CONFIG_VALUE_0=main
    export GIT_CONFIG_KEY_1=safe.directory GIT_CONFIG_VALUE_1='*'
}

# Create an empty git repository at $1.
new_repo() {
    git_identity
    mkdir -p "$1"
    git -C "$1" init --quiet
}

# Commit everything in repository $1 with message $2, hooks disabled.
commit_all() {
    git -C "$1" add -A
    git -C "$1" -c core.hooksPath=/dev/null commit --quiet -m "$2"
}

# Copy the listed repository paths (relative to REPO_ROOT) into directory $1.
copy_from_repo() {
    local dest="$1" path
    shift
    for path in "$@"; do
        mkdir -p "$dest/$(dirname "$path")"
        cp -R "$REPO_ROOT/$path" "$dest/$path"
    done
}
