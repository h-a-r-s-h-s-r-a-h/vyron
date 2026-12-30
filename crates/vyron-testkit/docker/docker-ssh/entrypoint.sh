#!/bin/sh
# See docker/debian-ssh/entrypoint.sh for how the keep-alive works.
set -eu

ssh-keygen -A >/dev/null 2>&1
registry serve /rig/registry.yml >/dev/null 2>&1 &
# Only the socket: no port, no TLS.
dockerd-entrypoint.sh dockerd --host=unix:///var/run/docker.sock --group docker >/var/log/dockerd.log 2>&1 &
until docker version >/dev/null 2>&1; do sleep 0.1; done
docker import -c 'CMD ["sh"]' /rig/base.tar 127.0.0.1:5000/base:1 >/dev/null
docker push -q 127.0.0.1:5000/base:1 >/dev/null

/usr/sbin/sshd -D -e &
cat >/dev/null || true
pkill -KILL -f '^sshd' 2>/dev/null || true
