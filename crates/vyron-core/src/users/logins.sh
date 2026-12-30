PATH="$PATH:/usr/sbin:/sbin"; LC_ALL=C; export PATH LC_ALL
echo '==> good <=='
if command -v last >/dev/null 2>&1; then last 2>/dev/null | head -n 100
elif command -v journalctl >/dev/null 2>&1; then
  journalctl -q --no-pager -o short-iso -t sshd -t sshd-session -g '^Accepted' -n 100 2>/dev/null
else grep -h 'sshd.*Accepted' /var/log/auth.log /var/log/secure /var/log/messages 2>/dev/null | tail -n 100; fi
if [ "$(id -u)" = 0 ]; then
  echo '==> failed <=='
  if command -v journalctl >/dev/null 2>&1 && [ -d /run/systemd/system ]; then
    journalctl -q --no-pager -o short-iso -t sshd -t sshd-session -g '^(Failed|Invalid user)' -n 100 2>/dev/null
  elif command -v lastb >/dev/null 2>&1; then lastb 2>/dev/null | head -n 100
  else grep -h 'sshd.*\(Failed\|Invalid user\)' /var/log/auth.log /var/log/secure /var/log/messages 2>/dev/null | tail -n 100; fi
fi
true
