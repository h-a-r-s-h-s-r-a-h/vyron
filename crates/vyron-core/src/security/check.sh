# Only reads. What needs root is left out without it.
PATH="$PATH:/usr/sbin:/sbin"; LC_ALL=C; export PATH LC_ALL
has() { command -v "$1" >/dev/null 2>&1; }
part() { printf '==> %s <==\n' "$1"; }
root=no; [ "$(id -u)" = 0 ] && root=yes
part root; echo "$root"
part sshd
said=$([ "$root" = yes ] && sshd -T 2>/dev/null)
if [ -n "$said" ]; then echo effective; printf '%s\n' "$said" | grep -i -E '^(port|permitrootlogin|passwordauthentication|permitemptypasswords) '
else echo files; cat /etc/ssh/sshd_config.d/*.conf /etc/ssh/sshd_config 2>/dev/null | sed '/^[[:space:]]*[Mm]atch[[:space:]]/,$d' \
  | sed 's/^[[:space:]]*//' | grep -i -E '^(port|permitrootlogin|passwordauthentication|permitemptypasswords)[[:space:]]'; fi
part firewall
if grep -q -i '^ENABLED=yes' /etc/ufw/ufw.conf 2>/dev/null; then echo ufw
elif has pidof && pidof -x firewalld >/dev/null 2>&1; then echo firewalld
elif [ "$root" = yes ] && { has nft && nft list ruleset 2>/dev/null; has iptables && iptables -S INPUT 2>/dev/null; } | grep -q -i -E 'policy drop|-P INPUT DROP'; then echo rules
elif has ufw || has firewall-cmd; then echo off
elif [ "$root" = yes ]; then echo none; fi
part fail2ban
if has fail2ban-client; then pgrep -f fail2ban-server >/dev/null 2>&1 && echo on || echo off; else echo none; fi
part updates
if has apt-get; then apt list --upgradable 2>/dev/null | grep -c -- '-security'
elif has dnf; then dnf -q -C updateinfo list --security 2>/dev/null | grep -c .; fi
part ports
if has ss; then ss -H -l -t -n 2>/dev/null | awk '{ print $4 }'; else netstat -l -t -n 2>/dev/null | awk '/^tcp/ { print $4 }'; fi
part secrets
find /var/www /srv /opt /home /root /etc/ssl/private -maxdepth 7 \( -name .git -o -name node_modules -o -name vendor -o -name .cache \) -prune -o -type f \
  \( -name .env -o -name '.env.*' -o -name id_rsa -o -name id_ed25519 -o -name id_ecdsa -o -name '*.key' -o -name .pgpass -o -name .my.cnf \) \
  ! -name '*.example' ! -name '*.sample' ! -name '*.dist' ! -name '*.template' -perm -004 -print 2>/dev/null | while IFS= read -r file; do
    # Others only get there through folders that let them in.
    folder=${file%/*} open=yes
    while [ -n "$folder" ]; do
      case $(stat -c %A -- "$folder" 2>/dev/null) in ?????????[xt]*) ;; *) open=no; break ;; esac
      folder=${folder%/*}
    done
    [ "$open" = yes ] && printf '%s\n' "$file"
  done | head -n 50
part admins; awk -F: '$3 == 0 && $1 != "root" { print $1 }' /etc/passwd
if [ "$root" = yes ]; then
  part empty; awk -F: '$2 == "" { print $1 }' /etc/shadow
  if has visudo; then part sudoers; visudo -c 2>&1 || echo WRONG; fi
fi
part mac
if [ -r /sys/fs/selinux/enforce ]; then [ "$(cat /sys/fs/selinux/enforce)" = 1 ] && echo 'SELinux on' || echo 'SELinux only warns'
elif [ "$(cat /sys/module/apparmor/parameters/enabled 2>/dev/null)" = Y ]; then echo 'AppArmor on'; fi
part denials; [ "$root" = yes ] && dmesg 2>/dev/null | grep -i -E 'avc: +denied|apparmor="DENIED"' | tail -n 20
true
