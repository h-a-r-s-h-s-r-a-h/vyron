#!/bin/sh
# Creates a throw-away certificate authority and a server certificate for the
# host name given in VYRON_GIT_HOSTNAME, then serves git over HTTPS.
# See docker/debian-ssh/entrypoint.sh for how the keep-alive works.
set -eu

host="${VYRON_GIT_HOSTNAME:-git.vyron.test}"
export VYRON_GIT_HOSTNAME="$host"

mkdir -p /srv/tls /srv/ca
if [ ! -f /srv/tls/server.crt ]; then
  openssl req -x509 -newkey rsa:2048 -nodes -days 3650 \
    -subj "/CN=VYRON Test Rig CA" \
    -keyout /srv/ca/ca.key -out /srv/ca/ca.crt >/dev/null 2>&1
  openssl req -newkey rsa:2048 -nodes -subj "/CN=$host" \
    -keyout /srv/tls/server.key -out /srv/tls/server.csr >/dev/null 2>&1
  printf 'subjectAltName=DNS:%s\n' "$host" > /srv/tls/ext.cnf
  openssl x509 -req -in /srv/tls/server.csr \
    -CA /srv/ca/ca.crt -CAkey /srv/ca/ca.key -CAcreateserial \
    -days 825 -extfile /srv/tls/ext.cnf -out /srv/tls/server.crt >/dev/null 2>&1
fi

# Apache's own environment file reads variables that may be unset.
set +u
. /etc/apache2/envvars
set -u
mkdir -p "$APACHE_RUN_DIR" "$APACHE_LOCK_DIR" "$APACHE_LOG_DIR"
apache2 -D FOREGROUND &

if [ "${VYRON_RIG_KEEPALIVE:-stdin}" = "forever" ]; then
  wait
else
  cat >/dev/null || true
fi
apache2ctl -k stop >/dev/null 2>&1 || true
