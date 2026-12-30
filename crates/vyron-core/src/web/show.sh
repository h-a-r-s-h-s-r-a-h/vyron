case $kind in
  nginx) nginx -V 2>&1; echo; nginx -T 2>&1 ;;
  apache) "$apache" -V 2>&1; echo; "$apache" -S 2>&1 ;;
  caddy) caddy version; echo; cat /etc/caddy/Caddyfile; echo; caddy adapt --pretty --config /etc/caddy/Caddyfile 2>&1 ;;
  php) for f in $(fpms); do "$f" -v; "$f" -tt; done 2>&1 ;;
  ssh) sshd -T 2>&1 ;;
esac
