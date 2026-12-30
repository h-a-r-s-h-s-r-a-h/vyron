set -f
stat=$(cat "/proc/$pid/stat" 2>/dev/null) || exit 81
set -- ${stat##*) }
[ "${20}" = "$start" ] || exit 81
p=$$
while [ "${p:-0}" -gt 1 ]; do
  [ "$p" = "$pid" ] && exit 82
  stat=$(cat "/proc/$p/stat" 2>/dev/null) || break
  set -- ${stat##*) }
  p=$2
done
