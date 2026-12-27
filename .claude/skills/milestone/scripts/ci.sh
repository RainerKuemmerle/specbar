#!/bin/bash
# Waits up to 25 minutes for GitHub's checks of COMMIT (a full id) and prints their results.
# Status 0 only if CI succeeded. Needs curl and jq, no login.
api=https://api.github.com/repos/RainerKuemmerle/specbar/actions/runs
[ -n "$1" ] || { echo "usage: ci.sh COMMIT" >&2; exit 2; }
for _ in $(seq 25); do
    runs=$(curl -s -m 20 "$api?head_sha=$1&per_page=10")
    result=$(jq -r '[.workflow_runs[]? | select(.name == "CI" and .status == "completed")][0].conclusion // empty' <<<"$runs")
    [ -n "$result" ] && break
    sleep 60
done
jq -r '.workflow_runs[]? | "\(.name) \(.status) \(.conclusion) \(.html_url)"' <<<"$runs"
[ "$result" = success ]
