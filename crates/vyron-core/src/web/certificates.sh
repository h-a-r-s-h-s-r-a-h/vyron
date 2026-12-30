# Expects: the certificate files of web servers as positional parameters.
command -v openssl >/dev/null 2>&1 || { echo 'openssl is not installed on this server.' >&2; exit 1; }
seen=' '
one() {
  real=$(readlink -f -- "$1") || return
  case $seen in *" $real "*) return ;; esac
  seen="$seen$real "
  printf '==> %s <==\n' "$1"
  openssl x509 -in "$1" -noout -enddate -subject -issuer -ext subjectAltName 2>&1
}
for f in /etc/letsencrypt/live/*/fullchain.pem "$@"; do [ -e "$f" ] && one "$f"; done
for f; do [ -e "$f" ] || printf '==> %s <==\nmissing\n' "$f"; done
true
