#!/bin/sh
# Starts sshd and keeps the container alive for as long as the test harness
# holds our standard input open. When the harness process ends (even by a
# crash) the pipe closes, this script ends, and `docker run --rm` removes the
# container. Set VYRON_RIG_KEEPALIVE=forever to run it by hand.
set -eu

ssh-keygen -A >/dev/null 2>&1
mkdir -p /run/sshd

# Let members of group "dockersock" use a mounted Docker socket, if there is one.
if [ -S /var/run/docker.sock ]; then
  gid=$(stat -c '%g' /var/run/docker.sock)
  getent group "$gid" >/dev/null 2>&1 || groupadd -g "$gid" dockersock
  group=$(getent group "$gid" | cut -d: -f1)
  usermod -aG "$group" deploy
fi

/usr/sbin/sshd -D -e &

if [ "${VYRON_RIG_KEEPALIVE:-stdin}" = "forever" ]; then
  wait
else
  cat >/dev/null || true
fi
pkill -KILL -f '^sshd' 2>/dev/null || true
