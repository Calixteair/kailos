#!/usr/bin/env bash
# Run the pre-commit checks inside one kailos-dev container start (called by
# .githooks/pre-commit through tools/dev/run.sh).
#
# Usage: precommit-checks.sh <snapshot-dir> <check>...
# The snapshot directory holds an export of the whole index. Checks: fmt-check
# and clippy (just recipes, run in the snapshot) and shellcheck (every shell
# file of the snapshot). Prints `pre-commit: <check> failed` for each failure
# and exits 1 if any failed.
set -euo pipefail

tools_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
snapshot="$1"
shift
cd "$snapshot"

# Same file selection as `just shellcheck`, applied to the snapshot.
run_shellcheck() {
    "$tools_dir/shellcheck.sh" --dir .
}

run_check() {
    case "$1" in
        shellcheck) run_shellcheck ;;
        *) just "$1" ;;
    esac
}

failed=0
for check in "$@"; do
    if ! run_check "$check"; then
        echo "pre-commit: $check failed" >&2
        failed=1
    fi
done
exit "$failed"
