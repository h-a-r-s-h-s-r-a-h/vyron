# Runs beside the database: on the server or in its container.
# Arguments: action, login, host, port, user, name. The password is in MYSQL_PWD.
action=$1 login=$2 host=$3 port=$4 user=$5 name=$6
fail() { printf '%s\n' "$1" >&2; exit 1; }
if [ "$login" = container ]; then
  root=${MARIADB_ROOT_PASSWORD:-$MYSQL_ROOT_PASSWORD}
  file=${MARIADB_ROOT_PASSWORD_FILE:-$MYSQL_ROOT_PASSWORD_FILE}
  [ -z "$root" ] && [ -r "$file" ] && root=$(cat "$file")
  if [ -n "$root" ] || [ -n "$MYSQL_ALLOW_EMPTY_PASSWORD$MARIADB_ALLOW_EMPTY_ROOT_PASSWORD" ]; then
    user=root MYSQL_PWD=$root
  else
    user=${MARIADB_USER:-$MYSQL_USER} MYSQL_PWD=${MARIADB_PASSWORD:-$MYSQL_PASSWORD}
  fi
  [ -n "$user" ] || fail "The variables of this container name no login."
  export MYSQL_PWD
fi
# For Adminer, which has no other way to learn it.
[ "$action" = login ] && { printf '%s\n%s' "$user" "$MYSQL_PWD"; exit; }
tool() {
  for tool; do command -v "$tool" >/dev/null 2>&1 && return; done
  fail "The program $1 is not installed here."
}
tool mysql mariadb
client=$tool
set --
[ -n "$host" ] && set -- -h "$host" -P "$port"
[ -n "$user" ] && set -- "$@" -u "$user"
# MariaDB refuses the certificate that MySQL makes for itself.
"$client" --version 2>/dev/null | grep -qi mariadb && set -- "$@" --skip-ssl-verify-server-cert
# Some servers keep their socket where their own client does not look.
if [ -z "$host" ] && "$client" "$@" -e 'SELECT 1' 2>&1 | grep -q 'ERROR 2002'; then
  set -- "$@" --protocol=tcp -h 127.0.0.1
fi
[ "$action" = dump ] && tool mysqldump mariadb-dump
case $action in
  info)
    exec "$tool" "$@" -N -B -e "
      SELECT 'version', VERSION();
      SELECT 'most', @@max_connections;
      SHOW GLOBAL STATUS WHERE Variable_name IN ('Uptime', 'Threads_connected');
      SELECT 'database', s.schema_name, COALESCE(SUM(t.data_length + t.index_length), 0)
        FROM information_schema.schemata s
        LEFT JOIN information_schema.tables t ON t.table_schema = s.schema_name
        GROUP BY s.schema_name" ;;
  dump)
    exec "$tool" "$@" --single-transaction --quick --routines --events --triggers --no-tablespaces "$name" ;;
  load)
    exec "$tool" "$@" "$name" ;;
esac
