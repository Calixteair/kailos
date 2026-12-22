#!/usr/bin/env bash
# Fetch the data `kailos-spec metrics` needs: one entry per merged pull request
# of the current repository, written to <out-dir>/pulls.json. Read-only: uses
# `gh api` (needs `gh` and a login) and `jq`, no write access to GitHub.
#
# Fields written (nothing else, no author or user name):
#   number, body, merged_at, commits [{sha, date}] (author date), reviews [{state}],
#   failed_runs = number of workflow runs whose conclusion is `failure` and whose
#   head commit is one of the pull request's commits. Cancelled, timed out and
#   skipped runs are not counted; a re-run replaces the run it retries.
set -euo pipefail
# A failing gh call inside $(…) must stop the script, not shorten the data.
shopt -s inherit_errexit

die() { echo "fetch-pr-data: $*" >&2; exit 1; }

usage() { die "usage: fetch-pr-data.sh <out-dir>"; }

check_tools() {
    command -v gh >/dev/null 2>&1 || die "gh not found; install the GitHub CLI (https://cli.github.com)"
    command -v jq >/dev/null 2>&1 || die "jq not found; install jq"
    gh auth status >/dev/null 2>&1 || die "gh is not logged in; run 'gh auth login'"
}

# JSON array of the commits of pull request $1.
pr_commits() {
    gh api --paginate "repos/{owner}/{repo}/pulls/$1/commits?per_page=100" \
        --jq '.[] | {sha, date: .commit.author.date}' | jq -s .
}

# JSON array of the review states of pull request $1.
pr_reviews() {
    gh api --paginate "repos/{owner}/{repo}/pulls/$1/reviews?per_page=100" \
        --jq '.[] | {state}' | jq -s .
}

# Number of failed workflow runs over the commit SHAs read from stdin.
count_failed_runs() {
    local sha total=0 n
    while IFS= read -r sha; do
        n="$(gh api --paginate "repos/{owner}/{repo}/actions/runs?head_sha=$sha&per_page=100" \
            --jq '.workflow_runs[] | select(.conclusion == "failure") | .id' | wc -l)"
        total=$((total + n))
    done
    echo "$total"
}

# One JSON object for the merged pull request given as JSON in $1.
build_entry() {
    local number commits reviews failed
    number="$(jq -r .number <<<"$1")"
    commits="$(pr_commits "$number")"
    reviews="$(pr_reviews "$number")"
    failed="$(jq -r '.[].sha' <<<"$commits" | count_failed_runs)"
    jq -c -n --argjson pr "$1" --argjson commits "$commits" \
        --argjson reviews "$reviews" --argjson failed "$failed" \
        '$pr + {commits: $commits, reviews: $reviews, failed_runs: $failed}'
}

main() {
    [[ $# -eq 1 && -n "$1" ]] || usage
    check_tools
    local out="$1" tmp line pulls
    mkdir -p "$out"
    tmp="$(mktemp "$out/pulls.json.XXXXXX")"
    trap 'rm -f "$tmp"' EXIT
    pulls="$(gh api --paginate 'repos/{owner}/{repo}/pulls?state=closed&per_page=100' \
        --jq '.[] | select(.merged_at != null) | {number, body, merged_at}')"
    while IFS= read -r line; do
        [[ -z "$line" ]] || build_entry "$line"
    done <<<"$pulls" | jq -s . >"$tmp"
    mv "$tmp" "$out/pulls.json"
    trap - EXIT
    echo "fetch-pr-data: wrote $out/pulls.json ($(jq length "$out/pulls.json") pull requests)" >&2
}

main "$@"
