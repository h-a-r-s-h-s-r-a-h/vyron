# Expects: tool, raw.
PATH="$PATH:/usr/sbin:/sbin"; LC_ALL=C; export PATH LC_ALL
if [ "$tool" = ufw ]; then
  echo '==> status <=='; ufw status verbose || exit
  echo '==> default <=='; sed -n 's/^DEFAULT_INPUT_POLICY=//p' /etc/default/ufw 2>/dev/null
  echo '==> added <=='; ufw show added
  echo '==> apps <=='
  ufw app list 2>/dev/null | sed -n '2,$s/^ *//p' | while IFS= read -r app; do
    printf 'app %s\n' "$app"
    ufw app info "$app" 2>/dev/null | sed -n '/^Port/,$s/^  *//p'
  done
else
  if firewall-cmd -q --state 2>/dev/null; then
    echo '==> status <=='; echo active
    echo '==> zone <=='; firewall-cmd --list-all || exit
    get() { firewall-cmd "$@"; }
  else
    echo '==> zone <=='; firewall-offline-cmd --list-all || exit
    get() { firewall-offline-cmd "$@"; }
  fi
  echo '==> apps <=='
  for app in $(get --list-services); do
    echo "app $app"
    get --info-service="$app" 2>/dev/null | sed -n 's/^  ports: //p' | tr ' ' '\n'
  done
fi
if [ "$raw" = yes ]; then
  echo '==> raw <=='
  if command -v nft >/dev/null 2>&1; then nft list ruleset; else iptables -S; ip6tables -S; fi 2>&1
fi
true
