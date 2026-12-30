PATH="$PATH:/usr/sbin:/sbin"; LC_ALL=C; export PATH LC_ALL
has() { command -v "$1" >/dev/null 2>&1; }
age() { for f; do [ -e "$f" ] && { stat -c %Y -- "$f"; break; }; done; }
echo '==> manager <=='
if has apt-get; then
  echo apt
  echo '==> read <=='; age /var/lib/apt/periodic/update-success-stamp /var/lib/apt/lists/partial /var/lib/apt/lists
  echo '==> updates <=='; apt list --upgradable 2>/dev/null
  echo '==> automatic <=='
  if has unattended-upgrade; then
    apt-config dump APT::Periodic::Unattended-Upgrade | grep -q '"[1-9]' && echo on || echo off
  else echo off; fi
elif has dnf; then
  echo dnf
  echo '==> read <=='; age /var/cache/dnf /var/cache/libdnf5
  echo '==> updates <=='; dnf -q -C check-update 2>/dev/null
  echo '==> security <=='; dnf -q -C updateinfo list --security 2>/dev/null
  echo '==> automatic <=='
  if systemctl is-enabled -q dnf-automatic.timer 2>/dev/null || systemctl is-enabled -q dnf-automatic-install.timer 2>/dev/null \
    || systemctl is-enabled -q dnf5-automatic.timer 2>/dev/null; then echo on; else echo off; fi
elif has apk; then
  echo apk
  echo '==> read <=='; age /var/cache/apk/APKINDEX.* /lib/apk/db/installed
  echo '==> updates <=='; apk version -l '<' 2>/dev/null
fi
echo '==> reboot <=='
if [ -f /var/run/reboot-required ]; then echo yes; cat /var/run/reboot-required.pkgs 2>/dev/null; fi
if has needrestart; then
  echo '==> restarts <=='; needrestart -b 2>/dev/null
elif has needs-restarting || dnf needs-restarting --help >/dev/null 2>&1; then
  dnf needs-restarting -r >/dev/null 2>&1; [ $? -eq 1 ] && echo yes
  echo '==> restarts <=='; dnf needs-restarting -s 2>/dev/null
fi
true
