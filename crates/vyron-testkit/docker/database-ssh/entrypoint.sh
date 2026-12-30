#!/bin/sh
# See docker/debian-ssh/entrypoint.sh for how the keep-alive works.
set -eu

ssh-keygen -A >/dev/null 2>&1

service mariadb start >/dev/null 2>&1
service postgresql start >/dev/null 2>&1
redis-server --bind 127.0.0.1 --requirepass vyron-db-pw --daemonize yes --save '' >/dev/null
mkdir -p /run/sshd
/usr/sbin/sshd -D -e &
cat >/dev/null || true
pkill -KILL -f '^sshd' 2>/dev/null || true
