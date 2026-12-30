# Expects: manager.
case $manager in
  systemd)
    echo '==> uptime <=='
    cat /proc/uptime
    echo '==> units <=='
    systemctl show --no-pager --property="$fields" '*.service' || exit
    echo '==> files <=='
    systemctl list-unit-files --no-legend --no-pager --type=service ;;
  timers)
    systemctl show --no-pager --property="$fields" '*.timer' ;;
  openrc)
    echo '==> units <=='
    rc-status --nocolor --servicelist || exit
    echo '==> enabled <=='
    rc-update show ;;
  sysv)
    echo '==> units <=='
    service --status-all 2>&1 || exit
    echo '==> enabled <=='
    for link in /etc/rc[2345].d/S??*; do [ -e "$link" ] && printf '%s\n' "${link##*/S??}"; done | sort -u ;;
  supervisor)
    # Its exit status also speaks of stopped programs, so the text decides.
    said=$(supervisorctl status 2>&1)
    case $said in
      error:* | *'refused connection'* | *'no such file'*) printf '%s\n' "$said" >&2; exit 1 ;;
    esac
    printf '%s\n' "$said" ;;
  pm2)
    # Asking would start PM2 when it does not run.
    process=$(cat "${PM2_HOME:-$HOME/.pm2}/pm2.pid" 2>/dev/null)
    if [ -n "$process" ] && [ -d "/proc/$process" ]; then pm2 jlist; else echo '[]'; fi ;;
esac
