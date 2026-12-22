# kailOS task runner. Every check runs inside the kailos-dev image through
# tools/dev/run.sh (rootless podman), so the host needs only git, just and podman.

set shell := ["bash", "-euo", "pipefail", "-c"]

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

# Shellcheck every shell file (*.sh, *.bats, .githooks/*).
shellcheck:
    {{run}} tools/shellcheck.sh

# Licences, advisories, bans and sources of the dependencies.
deny:
    {{run}} cargo deny check

# Scan the full git history for secrets; findings name commit and file.
secrets:
    {{run}} gitleaks git --config .gitleaks.toml --redact --verbose --no-banner .

# Check relative links of tracked Markdown files.
links:
    {{run}} tools/check-links.sh

# Parse every Mermaid block of docs/architecture (host + podman, not kailos-dev).
mermaid:
    tools/check-mermaid.sh

# Run all checks in order, stop at the first failure.
ci-local:
    {{run}} just _ci-local

[private]
_ci-local:
    #!/usr/bin/env bash
    set -euo pipefail
    for check in fmt-check clippy test shellcheck deny secrets links; do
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
