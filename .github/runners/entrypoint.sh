#!/usr/bin/env bash
set -euo pipefail

token=$(head -n 1)
if [ -z "$token" ]; then
  echo "entrypoint.sh: no registration token on stdin" >&2
  exit 1
fi
cd /home/runner/actions-runner
./config.sh --unattended --ephemeral --replace --disableupdate \
  --url "https://github.com/$RUNNER_REPO" \
  --token "$token" \
  --name "$RUNNER_NAME" \
  --labels "$RUNNER_LABELS" \
  --work _work
unset token
exec ./run.sh
