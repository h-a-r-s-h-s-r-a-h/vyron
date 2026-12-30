echo '==> who <=='; who 2>/dev/null
echo '==> sessions <=='
own=' '; p=$$
while [ "${p:-0}" -gt 1 ]; do
  own="$own$p "; p=$(awk '/^PPid:/ { print $2 }' "/proc/$p/status" 2>/dev/null)
done
for d in /proc/[0-9]*; do
  title=$(tr '\0' ' ' <"$d/cmdline" 2>/dev/null) || continue
  case $title in
    'sshd: '*@* | 'sshd-session: '*@*)
      pid=${d#/proc/}
      case $own in *" $pid "*) whose=own ;; *) whose=other ;; esac
      printf '%s|%s|%s|%s\n' "$pid" "$whose" "$(stat -c %Y "$d")" "${title#*: }" ;;
  esac
done
true
