old=$(hostname 2>/dev/null)
if command -v hostnamectl >/dev/null 2>&1 && [ -d /run/systemd/system ]; then hostnamectl set-hostname "$name" || exit 1
else printf '%s\n' "$name" > /etc/hostname && hostname "$name" || exit 1; fi
# Without an entry sudo and others wait for an answer about the new name.
short=${name%%.*}
grep -q -w -F -e "$name" /etc/hosts || printf '127.0.1.1 %s%s\n' "$name" "$([ "$short" = "$name" ] || echo " $short")" >> /etc/hosts
true
