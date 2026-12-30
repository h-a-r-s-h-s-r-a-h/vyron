PATH="$PATH:/usr/sbin:/sbin"; LC_ALL=C; export PATH LC_ALL
has() { command -v "$1" >/dev/null 2>&1; }
echo '==> addresses <=='
if has ip; then ip -o addr show scope global 2>/dev/null; else hostname -I 2>/dev/null; fi
echo '==> users <=='; who 2>/dev/null
echo '==> updates <=='
if has apt-get; then echo apt; apt list --upgradable 2>/dev/null
elif has dnf; then echo dnf; dnf -q -C check-update 2>/dev/null
  echo '==> security <=='; dnf -q -C updateinfo list --security 2>/dev/null
elif has apk; then echo apk; apk version -l '<' 2>/dev/null; fi
echo '==> reboot <=='
if [ -f /var/run/reboot-required ]; then echo yes
elif has needs-restarting; then needs-restarting -r >/dev/null 2>&1; [ $? -eq 1 ] && echo yes; fi
echo '==> certificates <=='
# What the web server here shows to visitors; needs no rights.
if has openssl && has timeout; then
  cat /etc/nginx/sites-enabled/* /etc/nginx/conf.d/*.conf /etc/nginx/http.d/*.conf /etc/apache2/sites-enabled/* /etc/httpd/conf.d/*.conf 2>/dev/null \
    | sed -n 's/^[[:space:]]*[Ss]erver_\{0,1\}[Nn]ame[[:space:]]\{1,\}\([^;[:space:]]*\).*/\1/p' \
    | grep '^[A-Za-z0-9.-]*\.[A-Za-z0-9-]*$' | sort -u | head -n 10 | while read -r name; do
      date=$(timeout 3 openssl s_client -connect 127.0.0.1:443 -servername "$name" </dev/null 2>/dev/null | openssl x509 -noout -enddate 2>/dev/null) || break
      printf '%s %s\n' "$name" "${date#notAfter=}"
    done
fi
echo '==> units <=='
[ -d /run/systemd/system ] && systemctl list-units --failed --plain --no-legend --no-pager 2>/dev/null
true
