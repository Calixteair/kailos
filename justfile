# kailOS task runner. Every check runs inside the kailos-dev image through
# tools/dev/run.sh (rootless podman), so the host needs only git, just and podman.

set shell := ["bash", "-euo", "pipefail", "-c"]
# Recipe arguments reach scripts as "$@", never re-split by the shell.
set positional-arguments := true

run := "tools/dev/run.sh"

# List the recipes.
default:
    @just --list

# Check Rust formatting.
fmt-check:
    {{run}} cargo fmt --all --check

# Lint with clippy, warnings are errors.
clippy:
    {{run}} cargo clippy --workspace --all-targets -- -D warnings

# Rust tests, then the bats suites.
test:
    {{run}} bash -c 'cargo test --workspace && bats -r tests/'

# Check specs, ADRs, citations and the traceability matrix; diff rules against origin/main when it exists.
spec-check:
    {{run}} bash -c 'base=(); if git rev-parse --verify --quiet "origin/main^{commit}" >/dev/null; then base=(--base origin/main); fi; cargo run -q -p kailos-spec -- check "${base[@]}" && cargo run -q -p kailos-spec -- matrix --check'

# Regenerate docs/traceability.md.
spec-matrix:
    {{run}} cargo run -q -p kailos-spec -- matrix

# Create a spec skeleton: just spec-new <slug> (author from `git config kailos.handle`, else a placeholder).
spec-new slug:
    {{run}} cargo run -q -p kailos-spec -- new {{quote(slug)}}

# Regenerate docs/process/metrics.md. GitHub data is fetched on the host (needs gh and its login).
metrics:
    #!/usr/bin/env bash
    set -euo pipefail
    dir="$(mktemp -d .kailos-metrics.XXXXXX)"
    trap 'rm -rf "$dir"' EXIT
    tools/fetch-pr-data.sh "$dir"
    {{run}} cargo run -q -p kailos-spec -- metrics --data "$dir"

# Shellcheck every shell file (*.sh, *.bats, .githooks/*).
shellcheck:
    {{run}} tools/shellcheck.sh

# Licences, advisories, bans and sources of the dependencies.
deny:
    {{run}} cargo deny check

# Scan the full git history for secrets; findings name commit and file.
secrets:
    {{run}} gitleaks git --config .gitleaks.toml --redact --verbose --no-banner .

# Fail when the working tree (untracked files included), the index or a file path holds an entry of the private forbidden-strings list; prints file:line or file names only, never the entry.
forbidden-scan:
    #!/usr/bin/env bash
    set -euo pipefail
    list="${XDG_CONFIG_HOME:-$HOME/.config}/kailos-dev/forbidden-strings"
    if [[ ! -f "$list" ]]; then
        echo "forbidden-scan: list not found (expected in the kailos-dev config directory)" >&2
        exit 2
    fi
    patterns="$(mktemp)"
    trap 'rm -f "$patterns"' EXIT
    # A blank pattern would match every line: drop blank and comment lines, like the pre-push hook.
    grep -v -e '^[[:space:]]*$' -e '^[[:space:]]*#' "$list" >"$patterns" || true
    if [[ ! -s "$patterns" ]]; then
        echo "forbidden-scan: the list has no entry" >&2
        exit 2
    fi
    fail() { echo "forbidden-scan: $1 failed" >&2; exit 2; }
    # git grep over one source ($@ = --untracked or --cached): file:line, then binary files by name.
    scan() {
        local rc=0 text all
        text="$(git grep --no-color -F -i -n -I -f "$patterns" "$@")" || rc=$?
        ((rc <= 1)) || fail "git grep"
        rc=0
        all="$(git grep --no-color -F -i -a -l -f "$patterns" "$@")" || rc=$?
        ((rc <= 1)) || fail "git grep"
        [[ -z "$text" ]] || printf '%s\n' "$text" | cut -d: -f1,2
        [[ -z "$all" ]] || comm -23 <(printf '%s\n' "$all" | sort -u) <(printf '%s\n' "$text" | cut -d: -f1 | sort -u)
    }
    rc=0
    paths="$(git ls-files --cached --others --exclude-standard | grep -F -i -f "$patterns")" || rc=$?
    ((rc <= 1)) || fail "path scan"
    hits="$( { [[ -z "$paths" ]] || printf '%s\n' "$paths"; scan --untracked; scan --cached; } | sort -u)"
    if [[ -n "$hits" ]]; then
        printf '%s\n' "$hits"
        exit 1
    fi

# Check the scoping triage list against the ADRs: just triage-check <list> [--adrs DIR] [--frozen LOG].
triage-check *args:
    tools/triage-check.sh "$@"

# Check relative links of tracked Markdown files.
links:
    {{run}} tools/check-links.sh

# Parse every Mermaid block of docs/architecture (host + podman, not kailos-dev).
mermaid:
    tools/check-mermaid.sh docs/architecture
    tools/check-mermaid.sh docs/process

# Run all checks in order, stop at the first failure.
ci-local:
    {{run}} just _ci-local

[private]
_ci-local:
    #!/usr/bin/env bash
    set -euo pipefail
    for check in fmt-check clippy test spec-check shellcheck deny secrets links; do
        echo "==> $check"
        if ! just "$check"; then
            echo "ci-local: FAILED: $check" >&2
            exit 1
        fi
    done
    echo "ci-local: OK"

# Enable the git hooks of .githooks/.
hooks:
    git config core.hooksPath .githooks

# Build the kailos-dev image.
image:
    {{run}} --build

# Remove kailos-dev images older than the current one.
image-prune:
    {{run}} --prune

# Build the packages and the signed test repository into out/repo/ (makepkg in a rootless container).
packages:
    {{run}} tools/pkg/build.sh

# Run the package tests in a lab VM (KVM) or a throwaway Arch container: just package-test [--lane vm|container].
package-test *args:
    tools/pkg/test.sh "$@"

# Run installer/repo-setup.sh in the throwaway test container, never on the host.
repo-setup:
    tools/pkg/test.sh --repo-setup

# Run kailos-lab, the disposable VM test bench (needs podman and /dev/kvm): just lab <args>.
lab *args:
    tools/lab/run.sh "$@"

# Build the kailos-lab image (and kailos-dev if missing).
lab-image:
    tools/lab/run.sh --build

# Run the KVM test suites of lab/tests/ in the lab container.
lab-test:
    tools/lab/run.sh --run bats -r /repo/lab/tests/

# Remove the kailos-lab container and its volumes (VMs, images, snapshots, build caches).
lab-reset:
    tools/lab/run.sh --reset
