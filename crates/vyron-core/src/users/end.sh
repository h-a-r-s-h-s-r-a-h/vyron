title=$(tr '\0' ' ' <"/proc/$pid/cmdline" 2>/dev/null) || exit 95
case $title in 'sshd: '*@* | 'sshd-session: '*@*) ;; *) exit 95 ;; esac
p=$$
while [ "${p:-0}" -gt 1 ]; do
  [ "$p" = "$pid" ] && exit 95
  p=$(awk '/^PPid:/ { print $2 }' "/proc/$p/status" 2>/dev/null)
done
kill "$pid"
