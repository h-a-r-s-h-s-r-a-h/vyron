# Ports the server itself listens on, and containers with a database port.
cat /proc/net/tcp /proc/net/tcp6 2>/dev/null | while read -r _ local _ state _; do
  [ "$state" = 0A ] || continue
  case ${local##*:} in
    0CEA) echo 'port 3306' ;;
    1538) echo 'port 5432' ;;
    6989) echo 'port 27017' ;;
    18EB) echo 'port 6379' ;;
  esac
done | sort -u
for socket in /run/mysqld/mysqld.sock /var/run/mysqld/mysqld.sock /var/lib/mysql/mysql.sock; do
  [ -S "$socket" ] && { echo 'socket 3306'; break; }
done
for socket in /run/postgresql/.s.PGSQL.5432 /var/run/postgresql/.s.PGSQL.5432 /tmp/.s.PGSQL.5432; do
  [ -S "$socket" ] && { echo 'socket 5432'; break; }
done
if [ "$containers" = yes ]; then
  if ids=$(engine ps -q 2>&1); then
    [ -z "$ids" ] || engine container inspect --format 'container {{json .Name}} {{json .Config.Image}} {{json .NetworkSettings.Ports}} {{json .NetworkSettings.Networks}}' $ids 2>/dev/null
  else
    printf 'refused %s\n' "$(printf %s "$ids" | tr '\n' ' ')"
  fi
fi
true
