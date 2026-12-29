#!/bin/sh
# Starts the built app on a virtual screen and uses it like a person, with the keyboard:
# creates a vault, restarts, tries a wrong password, unlocks, and opens the About dialog
# (its version text comes from the core). Saves a picture of every step; look at them.
# usage (inside the container): scripts/desktop/launch-check.sh <binary> <output folder>
set -eu
binary=$1 out=$2 password='launch check 1'
mkdir -p "$out"
rm -f "$out"/*.png
export HOME; HOME=$(mktemp -d)
unset XDG_DATA_HOME XDG_CONFIG_HOME XDG_CACHE_HOME || true
export WEBKIT_DISABLE_COMPOSITING_MODE=1
pid=
trap 'kill $pid 2>/dev/null || true' EXIT

fail() { echo "FAILED: $1"; cat "$out/app.log"; exit 1; }
start() {
  "$binary" >>"$out/app.log" 2>&1 &
  pid=$!
  window=$(timeout 30 xdotool search --sync --onlyvisible --name '^VYRON$' | head -n 1)
  [ -n "$window" ] || fail "no window appeared"
  xdotool windowfocus "$window" 2>/dev/null || true
  sleep 3
}
key() { xdotool key "$@"; sleep 1; }
text() { xdotool type --delay 30 "$1"; sleep 0.3; }
picture() { sleep 1; import -window root "$out/$1.png"; }

: >"$out/app.log"
start
picture 1-first-start
key Tab; key Return          # "Use the system keychain"; there is none here
picture 2-no-keychain
text "$password"; key Return # Enter in the first field: the second is still empty
picture 3-mismatch
key Tab; text "$password"; key Return   # the first field kept its text
picture 4-created
vault=$(find "$HOME" -name vault.bin)
[ -n "$vault" ] || fail "no vault file was written"
[ "$(stat -c %a "$vault")" = 600 ] || fail "the vault file is not private"
kill "$pid"; wait "$pid" 2>/dev/null || true

start
picture 5-locked
text 'wrong password'; key Return
picture 6-wrong-password
text "$password"; key Return
picture 7-unlocked
key ctrl+k; text about; key Return
picture 8-about
kill -0 "$pid" 2>/dev/null || fail "the app died"
if grep -rlF "$password" "$HOME" "$out/app.log"; then fail "the password is readable on disk"; fi
echo "vault created, reopened, and private; memory of the core process: $(awk '/VmRSS/ {print int($2/1024) " MB"}' "/proc/$pid/status")"
cat "$out/app.log"
