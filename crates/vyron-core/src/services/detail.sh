# Expects: manager, name.
echo '==> status <=='
case $manager in
  systemd) systemctl status --no-pager --full --lines=0 -- "$name" ;;
  openrc) rc-service -- "$name" status ;;
  sysv) service "$name" status ;;
  supervisor) supervisorctl status "$name" ;;
  pm2) pm2 describe "$name" --no-color ;;
esac 2>&1
echo '==> files <=='
case $manager in
  systemd) systemctl cat --no-pager -- "$name" 2>&1 ;;
  openrc | sysv)
    for file in "/etc/init.d/$name" "/etc/conf.d/$name" "/etc/default/$name"; do
      [ -r "$file" ] && { printf '# %s\n' "$file"; cat -- "$file"; echo; }
    done ;;
esac
true
