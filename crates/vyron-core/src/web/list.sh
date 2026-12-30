site() { printf 'site %s %s %s\n' "$1" "$2" "$3"; }
words() { sed -n "s/^[[:space:]]*$1[[:space:]]\{1,\}\([^;#]*\).*/$2 \1/p" "$3" 2>/dev/null; }
detail() {
  case $kind in
    nginx) words server_name name "$1"; words listen listen "$1"; words ssl_certificate certificate "$1" ;;
    apache)
      words '[Ss]erver[Nn]ame' name "$1"; words '[Ss]erver[Aa]lias' name "$1"
      sed -n 's/^[[:space:]]*<VirtualHost[[:space:]]\{1,\}\([^>]*\)>.*/listen \1/p' "$1" 2>/dev/null
      words SSLCertificateFile certificate "$1" ;;
  esac
}
# Sites as links from one folder to another, and files that are read when they end in .conf.
folders() {
  for f in "$1"/sites-available/*; do
    [ -f "$f" ] || continue
    on=0
    for l in "$1"/sites-enabled/*; do [ "$l" -ef "$f" ] && on=1; done
    site "$on" 1 "$f"; detail "$f"
  done
  for f in "$1"/sites-enabled/*; do
    [ -f "$f" ] && [ ! -L "$f" ] && { site 1 0 "$f"; detail "$f"; }
  done
  for f in "$1"/conf.d/*.conf "$1"/http.d/*.conf; do
    [ -f "$f" ] && { site 1 1 "$f"; detail "$f"; }
  done
  for f in "$1"/conf.d/*.conf.disabled "$1"/http.d/*.conf.disabled; do
    [ -f "$f" ] && { site 0 1 "$f"; detail "$f"; }
  done
}
file() { [ -f "$1" ] && printf 'file %s\n' "$1"; }
if command -v nginx >/dev/null 2>&1; then
  kind=nginx; echo "server nginx $(nginx -v 2>&1 | sed 's/.*nginx\///')"
  file /etc/nginx/nginx.conf; folders /etc/nginx
fi
if [ -n "$apache" ]; then
  kind=apache; echo "server apache $("$apache" -v 2>/dev/null | sed -n 's/.*Apache\/\([^ ]*\).*/\1/p')"
  file /etc/apache2/apache2.conf; file /etc/httpd/conf/httpd.conf; file /etc/apache2/httpd.conf
  folders /etc/apache2; folders /etc/httpd
fi
if command -v caddy >/dev/null 2>&1; then
  kind=caddy; echo "server caddy $(caddy version 2>/dev/null | cut -d ' ' -f 1)"
  file /etc/caddy/Caddyfile
  sed -n 's/^\([^[:space:]#({][^{]*\){[[:space:]]*$/name \1/p' /etc/caddy/Caddyfile 2>/dev/null
fi
found=$(fpms)
if [ -n "$found" ]; then
  echo "server php $(for f in $found; do "$f" -v 2>/dev/null | sed -n '1s/^PHP \([^ ]*\).*/\1/p'; done | tr '\n' ' ')"
  for f in /etc/php/*/fpm/php-fpm.conf /etc/php/*/fpm/php.ini /etc/php/*/fpm/pool.d/*.conf /etc/php-fpm.conf /etc/php-fpm.d/*.conf; do file "$f"; done
fi
if [ -f /etc/ssh/sshd_config ]; then
  echo "server ssh $(sshd -V 2>&1 | sed -n 's/.*OpenSSH_\([^ ,]*\).*/\1/p' | head -n 1)"
  file /etc/ssh/sshd_config
  for f in /etc/ssh/sshd_config.d/*.conf; do file "$f"; done
fi
true
