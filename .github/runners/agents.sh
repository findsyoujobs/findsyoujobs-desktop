#!/usr/bin/env bash
set -euo pipefail

usage="usage: agents.sh <start or stop>"
action=${1:?$usage}
runners=$(cd "$(dirname "$0")" && pwd)
home=$HOME/actions-runner-linux
logs=$HOME/Library/Logs/findsyoujobs-runners
domain=gui/$(id -u)
versions="22.04 24.04"
numbers="1 2"

plist() {
  local name=$1
  shift
  cat <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>com.findsyoujobs.runners.$name</string>
  <key>ProgramArguments</key>
  <array>
$(for arg in "$@"; do printf '    <string>%s</string>\n' "$arg"; done)
  </array>
  <key>EnvironmentVariables</key>
  <dict>
    <key>PATH</key>
    <string>/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin</string>
  </dict>
  <key>RunAtLoad</key>
  <true/>
  <key>KeepAlive</key>
  <true/>
  <key>StandardOutPath</key>
  <string>$logs/$name.log</string>
  <key>StandardErrorPath</key>
  <string>$logs/$name.log</string>
</dict>
</plist>
EOF
}

case $action in
  start)
    mkdir -p "$home" "$logs" "$HOME/Library/LaunchAgents"
    cp "$runners/Dockerfile" "$runners/entrypoint.sh" "$runners/vm.sh" "$runners/linux-runner.sh" "$home/"
    plist vm "$home/vm.sh" > "$HOME/Library/LaunchAgents/com.findsyoujobs.runners.vm.plist"
    launchctl bootstrap "$domain" "$HOME/Library/LaunchAgents/com.findsyoujobs.runners.vm.plist"
    for version in $versions; do
      for number in $numbers; do
        name=linux-$version-$number
        plist "$name" "$home/linux-runner.sh" "$version" "$number" > "$HOME/Library/LaunchAgents/com.findsyoujobs.runners.$name.plist"
        launchctl bootstrap "$domain" "$HOME/Library/LaunchAgents/com.findsyoujobs.runners.$name.plist"
      done
    done
    ;;
  stop)
    for version in $versions; do
      for number in $numbers; do
        launchctl bootout "$domain/com.findsyoujobs.runners.linux-$version-$number"
      done
    done
    launchctl bootout "$domain/com.findsyoujobs.runners.vm"
    colima stop fyj-runners
    ;;
  *)
    echo "$usage" >&2
    exit 1
    ;;
esac
