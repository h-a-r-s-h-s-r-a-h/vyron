PATH="$PATH:/usr/sbin:/sbin"; export PATH
echo '==> addresses <=='
if command -v ip >/dev/null 2>&1; then ip -o addr show 2>/dev/null | awk '{print $2, $4}'; else hostname -I 2>/dev/null; fi
echo '==> routes <=='
if command -v ip >/dev/null 2>&1; then ip route 2>/dev/null; ip -6 route 2>/dev/null; else netstat -rn 2>/dev/null; fi
echo '==> resolvers <=='
# systemd-resolved hides the real ones behind its own address.
if grep -q '^nameserver 127\.0\.0\.53' /etc/resolv.conf 2>/dev/null && command -v resolvectl >/dev/null 2>&1; then
  resolvectl dns 2>/dev/null | grep ': .'
else grep -E '^(nameserver|search)' /etc/resolv.conf 2>/dev/null; fi
true
