#!/bin/bash
# Local upgrade. Never quit a working app until the replacement is staged.
set -euo pipefail
umask 077
cd "$(dirname "$0")/.."
app="${1:?expected a signed Spritz.app}"
dest=/Applications/Spritz.app
mode="${2:---install}"
case "$mode" in --install|--check) ;; *) exit 2 ;; esac
fail() { echo "Spritz: $*" >&2; exit 1; }
verify() {
  [[ -d "$1" && ! -L "$1" && -x "$1/Contents/MacOS/Spritz" ]] || fail "invalid bundle"
  [[ "$(plutil -extract CFBundleIdentifier raw "$1/Contents/Info.plist")" == io.github.todd866.Spritz ]] || fail "unexpected bundle ID"
  [[ -s "$1/Contents/Resources/AppIcon.icns" ]] || fail "missing icon"
  codesign --verify --deep --strict "$1"
}
verify "$app"
existing=0
if [[ -e "$dest" || -L "$dest" ]]; then
  existing=1
  verify "$dest"
  req=$(codesign -dr - "$dest" 2>&1 | sed -n 's/^designated => //p')
  [[ -n "$req" ]] || fail "missing installed signing requirement"
  codesign --verify -R="$req" "$app"
  old=$(plutil -extract CFBundleVersion raw "$dest/Contents/Info.plist")
  new=$(plutil -extract CFBundleVersion raw "$app/Contents/Info.plist")
  [[ "$old" =~ ^[0-9]+$ && "$new" =~ ^[0-9]+$ && "$new" -ge "$old" ]] || fail "refusing downgrade"
fi
"$app/Contents/MacOS/Spritz" --telemetry >/dev/null
work=$(mktemp -d "${TMPDIR:-/tmp}/spritz-check.XXXXXX")
stage=
changed=0
was_running=0
success=0
pid_for_dest() {
  local p status=0 ids
  ids=$(pgrep -u "$(id -u)" -x Spritz) || status=$?
  [[ "$status" -le 1 ]] || return 2
  for p in $ids; do
    [[ "$(ps -p "$p" -o comm=)" == "$dest/Contents/MacOS/Spritz" ]] || return 2
    echo "$p"
  done
}
stop_installed() {
  local p
  p=$(pid_for_dest) || return 1
  [[ -n "$p" ]] || return 0
  [[ "$p" =~ ^[0-9]+$ ]] || return 1
  kill -TERM "$p" || return 1
  for _ in {1..50}; do
    kill -0 "$p" 2>/dev/null || return 0
    sleep 0.1
  done
  return 1
}
finish() {
  trap - EXIT INT TERM
  set +e
  if (( !success )); then
    if (( changed )); then
      echo "Verification failed. Restoring the previous installation." >&2
      if ! stop_installed; then echo "Cannot stop new process. Preserved $stage" >&2; exit 1; fi
      if (( existing )); then
        "$work/check" swap "$dest" "$stage/Spritz.app" || { echo "Recovery copy in $stage" >&2; exit 1; }
      else
        mv "$dest" "$stage/Spritz.app" || exit 1
      fi
    fi
    if (( was_running )); then open -g "$dest"; fi
  fi
  if [[ -n "$stage" ]]; then rm -rf "$stage"; fi
  rm -rf "$work"
}
trap finish EXIT
trap 'exit 130' INT TERM
xcrun swiftc -module-cache-path "$work/cache" scripts/InstallCheck.swift -o "$work/check"
mkdir "$work/a" "$work/b"
touch "$work/a/item"
"$work/check" swap "$work/a" "$work/b"
[[ -f "$work/b/item" ]] || fail "bundle exchange unavailable"
"$work/check" swap "$work/a" "$work/b"
[[ -f "$work/a/item" ]] || fail "rollback unavailable"
echo "Verified signed bundle, identity, launch probe and atomic rollback."
[[ "$mode" == --install ]] || exit 0
stage=$(mktemp -d /Applications/.spritz-upgrade.XXXXXX)
ditto "$app" "$stage/Spritz.app"
verify "$stage/Spritz.app"
if (( existing )); then
  codesign --verify -R="$req" "$stage/Spritz.app"
  state="$HOME/.local/state/spritz"
  mkdir -p "$state"
  backup=$(mktemp -d "$state/previous.XXXXXX")
  ditto "$dest" "$backup/Spritz.app"
  verify "$backup/Spritz.app"
  echo "Backup at $backup/Spritz.app"
fi
running=$(pid_for_dest) || fail "cannot identify the running app"
if [[ -n "$running" ]]; then
  [[ "$running" =~ ^[0-9]+$ ]] || fail "multiple app instances"
  "$work/check" tap "$running" || fail "existing keyboard tap unavailable, leaving app running"
  stop_installed || fail "previous instance still running"
  was_running=1
fi
if (( existing )); then
  "$work/check" swap "$dest" "$stage/Spritz.app"
else
  mv "$stage/Spritz.app" "$dest"
fi
changed=1
verify "$dest"
open -g "$dest"
sleep 1
pid=$(pid_for_dest) || fail "unexpected process after launch"
[[ "$pid" =~ ^[0-9]+$ ]] || fail "app did not start"
"$work/check" tap "$pid" || fail "keyboard tap unavailable"
sleep 1
[[ "$(pid_for_dest)" == "$pid" ]] || fail "new instance exited"
success=1
echo "Installed Spritz $(plutil -extract CFBundleShortVersionString raw "$dest/Contents/Info.plist")"
