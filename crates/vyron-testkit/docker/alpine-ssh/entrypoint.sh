#!/bin/sh
# See docker/debian-ssh/entrypoint.sh for how the keep-alive works.
set -eu

ssh-keygen -A >/dev/null 2>&1

/usr/sbin/sshd -D -e &

if [ "${VYRON_RIG_KEEPALIVE:-stdin}" = "forever" ]; then
  wait
else
  cat >/dev/null || true
fi
pkill -KILL -f '^sshd' 2>/dev/null || true
