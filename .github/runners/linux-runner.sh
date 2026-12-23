#!/usr/bin/env bash
set -euo pipefail

usage="usage: linux-runner.sh <Ubuntu version: 22.04 or 24.04> <slot number>"
ubuntu=${1:?$usage}
slot=${2:?$usage}
context=colima-fyj-runners
repo=findsyoujobs/findsyoujobs
name=linux-$ubuntu-$slot

while true; do
  gh api -X POST "repos/$repo/actions/runners/registration-token" --jq .token \
    | docker --context "$context" run --interactive --rm \
        --name "$name" \
        --label findsyoujobs-runner \
        --env RUNNER_REPO="$repo" \
        --env RUNNER_NAME="$name" \
        --env RUNNER_LABELS="ubuntu-$ubuntu-local,$name" \
        "findsyoujobs-runner:$ubuntu"
done
