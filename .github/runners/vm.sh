#!/usr/bin/env bash
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
context=colima-fyj-runners

docker_answers() {
  curl -fsS --max-time 60 --unix-socket "$HOME/.colima/fyj-runners/docker.sock" http://localhost/_ping >/dev/null
}

if ! docker_answers; then
  vms=$(colima list --json)
  if grep '"name":"fyj-runners"' <<<"$vms" | grep -qv '"status":"Stopped"'; then
    echo "vm.sh: fyj-runners is not stopped and Docker does not answer, so vm.sh force-stops it" >&2
    colima stop --force fyj-runners
  fi
fi
colima start fyj-runners --cpu 6 --memory 14 --disk 100 --vm-type vz --arch aarch64 --runtime docker --activate=false
for ubuntu in 22.04 24.04; do
  docker --context "$context" build --build-arg UBUNTU="$ubuntu" --tag "findsyoujobs-runner:$ubuntu" "$here"
done
while docker_answers; do
  sleep 30
done
echo "vm.sh: Docker in fyj-runners stopped answering" >&2
exit 1
