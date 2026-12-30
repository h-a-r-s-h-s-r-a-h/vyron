# Files that are often looked for, with what VYRON needs to know about each.
for file in \
  /var/log/nginx/*.log /var/log/apache2/*.log /var/log/httpd/*_log /var/log/httpd/*.log \
  /var/log/caddy/*.log /var/log/syslog /var/log/messages /var/log/auth.log /var/log/secure \
  /var/log/kern.log /var/log/cron /var/log/cron.log /var/log/mail.log /var/log/maillog \
  /var/log/php*-fpm.log /var/log/php-fpm/*.log /var/log/mysql/*.log /var/log/mariadb/*.log \
  /var/log/postgresql/*.log /var/log/redis/*.log /var/log/letsencrypt/letsencrypt.log \
  /var/log/supervisor/*.log /var/log/fail2ban.log /var/log/ufw.log /var/log/dpkg.log \
  /var/log/apt/history.log /var/log/dnf.log /var/log/cloud-init-output.log; do
  [ -f "$file" ] || continue
  if [ -r "$file" ]; then readable=1; else readable=0; fi
  printf '%s %s\n' "$readable" "$(stat -c '%s %Y %n' -- "$file")"
done
true
