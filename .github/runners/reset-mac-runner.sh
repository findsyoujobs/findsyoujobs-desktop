#!/usr/bin/env bash
set -euo pipefail

rustup_version=1.29.4
rustup_sha256=217d1f3386b158fa54c14e234bf59b060abfb955d511e2603e94ace0467796f8
root=$(cd "$RUNNER_TEMP/../.." && pwd)
if [ "$HOME" != "$root/home" ]; then
  echo "HOME is $HOME, not the runner home $root/home, so the reset deletes nothing" >&2
  exit 1
fi
for dir in "$HOME" "$RUNNER_TOOL_CACHE" "$GITHUB_WORKSPACE"; do
  mkdir -p "$dir"
  chmod -R u+w "$dir"
  find "$dir" -mindepth 1 -delete
done
if ! echo "$rustup_sha256  $root/rustup-init" | shasum -a 256 -c - >/dev/null 2>&1; then
  echo "$root/rustup-init is not rustup-init $rustup_version: its SHA-256 is not $rustup_sha256" >&2
  exit 1
fi
"$root/rustup-init" -y --no-modify-path --profile minimal --default-toolchain none
echo "Emptied $HOME, $RUNNER_TOOL_CACHE and $GITHUB_WORKSPACE, and installed rustup $rustup_version, before the job"
