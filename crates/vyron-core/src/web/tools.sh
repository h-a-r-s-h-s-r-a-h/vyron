# Expects: kind. Defines check and again.
PATH="$PATH:/usr/local/sbin:/usr/sbin:/sbin"; export PATH
apache=$(command -v apachectl || command -v apache2ctl || command -v httpd)
fpms() { for f in /usr/sbin/php-fpm*; do [ -x "$f" ] && echo "$f"; done; }
check() {
  case $kind in
    nginx) nginx -t ;;
    apache) "$apache" -t ;;
    caddy) caddy validate --config /etc/caddy/Caddyfile ;;
    php) for f in $(fpms); do "$f" -t || return; done ;;
    ssh) sshd -t ;;
  esac
}
runs() { command -v systemctl >/dev/null 2>&1 && systemctl is-active -q "$1" 2>/dev/null; }
# Reloads by the service that runs, or else directly.
again() {
  case $kind in
    nginx) if runs nginx; then systemctl reload nginx; else nginx -s reload; fi ;;
    apache)
      if runs apache2; then systemctl reload apache2
      elif runs httpd; then systemctl reload httpd
      else "$apache" -k graceful; fi ;;
    caddy) if runs caddy; then systemctl reload caddy; else caddy reload --config /etc/caddy/Caddyfile; fi ;;
    php)
      done=
      for f in $(fpms); do
        v=${f##*/php-fpm}
        for unit in "php$v-fpm" "php-fpm$v"; do
          runs "$unit" && { systemctl reload "$unit" || return; done=yes; break; }
        done
      done
      [ -n "$done" ] || { echo 'No service of PHP-FPM is running.' >&2; return 1; } ;;
    ssh)
      if runs ssh; then systemctl reload ssh
      elif runs sshd; then systemctl reload sshd
      else kill -HUP "$(cat /run/sshd.pid)"; fi ;;
  esac
}
