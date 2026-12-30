#!/bin/sh
# Measures the built app on a virtual screen: time to a window that shows something, and the
# memory of every process that belongs to it. Results go to docs/PERFORMANCE.md by hand.
# usage (inside the container): scripts/desktop/measure.sh <binary>
set -eu
binary=$1
export HOME; HOME=$(mktemp -d)
unset XDG_DATA_HOME XDG_CONFIG_HOME XDG_CACHE_HOME || true
export WEBKIT_DISABLE_COMPOSITING_MODE=1
pid=
trap 'kill $pid 2>/dev/null || true' EXIT

now() { date +%s%3N; }
start() { "$binary" >/dev/null 2>&1 & pid=$!; }
stop() { kill "$pid"; wait "$pid" 2>/dev/null || true; }
key() { xdotool key "$@"; sleep 1; }
text() { xdotool type --delay 30 "$1"; sleep 0.3; }

# The app draws one plain colour until its page is ready, then text and a logo.
until_drawn() {
  while :; do
    colours=$(import -window root -resize 25% -format %k info: 2>/dev/null || echo 0)
    [ "$colours" -gt 50 ] && return
    [ $(($(now) - began)) -lt 30000 ] || { echo 'nothing was drawn'; exit 1; }
  done
}

# Proportional memory: what several processes share is only counted once.
memory() {
  total=0
  for process in $(ps -eo pid=,comm= | awk '/vyron-app|WebKit/ { print $1 }'); do
    name=$(cat "/proc/$process/comm")
    set -- $(awk '/^(Rss|Pss|Private_Clean|Private_Dirty):/ { v[$1] = $2 }
      END { print int(v["Rss:"] / 1024), int(v["Pss:"] / 1024), int((v["Private_Clean:"] + v["Private_Dirty:"]) / 1024) }' \
      "/proc/$process/smaps_rollup")
    echo "  $name: resident $1 MB, proportional $2 MB, private $3 MB"
    total=$((total + $2))
  done
  echo "  together: $total MB"
}

for round in 1 2 3 4 5; do
  began=$(now)
  start
  until_drawn
  echo "start $round: $(($(now) - began)) ms"
  sleep 1
  stop
  sleep 1
done

start
sleep 4
key Tab; key Return
text 'measure it 1'; key Tab; text 'measure it 1'; key Return
sleep 5
echo 'open, no terminal:'
memory
key ctrl+k; text 'terminal on this computer'; key Return
sleep 3
text 'seq 200000'; key Return
sleep 5
import -window root "${TMPDIR:-/tmp}/measure.png"
echo 'one terminal, after 200,000 lines:'
memory
mkdir -p target/launch && cp "${TMPDIR:-/tmp}/measure.png" target/launch/measure.png
