# The crontab of the user this runs as, and with files=yes those of the system.
echo '==> now <=='
date '+%Y-%m-%d %H:%M'
date '+%Z'
if [ "$files" = yes ]; then
  for f in /etc/crontab /etc/cron.d/*; do
    case $f in *.placeholder | *.dpkg-* | *'~') continue ;; esac
    [ -f "$f" ] && [ -r "$f" ] && { printf '==> file %s <==\n' "$f"; cat -- "$f"; echo; }
  done
fi
echo '==> crontab <=='
# Without a crontab the program says so and fails. That is an empty one.
said=$(crontab -l 2>&1 >/dev/null) || case $said in
  *[Nn]'o crontab'* | *"can't open"*) exit 0 ;;
  *) printf '%s\n' "$said" >&2; exit 1 ;;
esac
crontab -l
