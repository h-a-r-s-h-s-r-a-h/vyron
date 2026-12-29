#!/bin/sh
# Starts the built app on a virtual screen and proves that it really runs: opens the About
# dialog with the keyboard (its version text comes from the core) and saves two pictures.
# usage (inside the container): scripts/desktop/launch-check.sh <binary> <output folder>
set -eu
binary=$1 out=$2
mkdir -p "$out"
export HOME; HOME=$(mktemp -d)
export WEBKIT_DISABLE_COMPOSITING_MODE=1
"$binary" >"$out/app.log" 2>&1 &
pid=$!
trap 'kill $pid 2>/dev/null || true' EXIT
window=$(timeout 30 xdotool search --sync --onlyvisible --name '^VYRON$' | head -n 1)
[ -n "$window" ] || { echo "no window appeared"; cat "$out/app.log"; exit 1; }
sleep 4
import -window root "$out/home.png"
xdotool key ctrl+k; sleep 1
xdotool type --delay 40 about; sleep 1
xdotool key Return; sleep 2
import -window root "$out/about.png"
kill -0 "$pid" || { echo "the app died"; cat "$out/app.log"; exit 1; }
echo "window $window is up; memory of the core process: $(awk '/VmRSS/ {print int($2/1024) " MB"}' /proc/$pid/status)"
cat "$out/app.log"
