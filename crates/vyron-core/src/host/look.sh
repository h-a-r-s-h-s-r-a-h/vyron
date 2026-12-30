LC_ALL=C; export LC_ALL
has() { command -v "$1" >/dev/null 2>&1; }
echo '==> name <=='; hostname 2>/dev/null || cat /proc/sys/kernel/hostname
echo '==> clock <=='; date +%s
echo '==> zone <=='
zone=$(readlink /etc/localtime 2>/dev/null)
case $zone in *zoneinfo/*) echo "${zone#*zoneinfo/}" ;; *) cat /etc/timezone 2>/dev/null || date +%Z ;; esac
echo '==> synchronized <=='
if has timedatectl && said=$(timedatectl show -p NTPSynchronized --value 2>/dev/null); then echo "$said"
elif has chronyc && said=$(chronyc -n tracking 2>/dev/null); then
  case $said in *'Leap status     : Normal'*) echo yes ;; *) echo no ;; esac
fi
echo '==> source <=='
if has chronyc && said=$(chronyc tracking 2>/dev/null); then printf '%s\n' "$said" | grep -E '^(Reference ID|System time|Leap status)'
elif has timedatectl; then timedatectl timesync-status 2>/dev/null | sed 's/^ *//' | grep -E '^(Server|Offset|Poll interval)'
elif pidof ntpd >/dev/null 2>&1; then echo 'ntpd is running'; fi
echo '==> zones <=='
if [ -r /usr/share/zoneinfo/tzdata.zi ]; then awk '/^Z / { print $2 } /^L / { print $3 }' /usr/share/zoneinfo/tzdata.zi | sort
elif has timedatectl; then timedatectl list-timezones 2>/dev/null; fi
true
