#!/bin/sh
# Uses the built app with a real test server, like a person with a keyboard: adds the server,
# trusts its key, looks at every view, edits a file, opens a terminal. Look at the pictures.
# usage (inside the container): scripts/desktop/server-check.sh <binary> <output folder> <address>
# The server is the one of docs/guides/TEST_RIG.md, section 6. Never use a real one.
set -eu
binary=$1 out=$2 address=$3
mkdir -p "$out"
rm -f "$out"/*.png
export HOME; HOME=$(mktemp -d)
unset XDG_DATA_HOME XDG_CONFIG_HOME XDG_CACHE_HOME || true
export WEBKIT_DISABLE_COMPOSITING_MODE=1
"$binary" >"$out/app.log" 2>&1 &
pid=$!
trap 'kill $pid 2>/dev/null || true' EXIT

key() { xdotool key "$@"; sleep 0.5; }
text() { xdotool type --delay 20 "$1"; sleep 0.3; }
number=0
picture() { sleep "${2:-1.5}"; number=$((number + 1)); import -window root "$out/$(printf %02d $number)-$1.png"; }
# The palette leads everywhere, so nothing here depends on where a button is.
run() { key ctrl+k; text "$1"; sleep 0.4; key Return; }

sleep 4
key Tab; key Return
text 'server check'; key Tab; text 'server check'; key Return
sleep 4
run 'add server'
picture dialog
text "$address"; key Tab; key Tab; text rig; key Tab
picture dialog-filled
key Tab; text deploy; key Tab; key Tab; text deploy-test-pw; key Return
picture host-key 4
key Tab; key Tab; key Return # Trust and connect
picture overview 9
run '/home/deploy/site'
picture files 3
run '/home/deploy/site/.env'
picture editor 3
key ctrl+End; text 'WRITTEN=by-the-real-app'; key ctrl+s
picture saved 3
for view in Projects Processes Services Logs Database Tunnels 'Web server' Security Users Disks Network System; do
  run "$view of rig"
  picture "$(echo "$view" | tr 'A-Z ' 'a-z-')" 4
done
run 'new terminal on rig'
sleep 3
text 'stty size; cat ~/site/.env'; key Return
picture terminal 2
kill -0 "$pid" || { echo 'the app died'; exit 1; }
if grep -rlF 'deploy-test-pw' "$HOME" "$out/app.log"; then echo 'the password is readable on disk'; exit 1; fi
echo 'done; look at the pictures'
cat "$out/app.log"
