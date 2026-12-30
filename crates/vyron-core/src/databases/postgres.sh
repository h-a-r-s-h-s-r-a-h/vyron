# Runs beside the database: on the server or in its container.
# Arguments: action, login, host, port, user, name. The password is in PGPASSWORD.
action=$1 login=$2 host=$3 port=$4 user=$5 name=$6
if [ "$login" = container ]; then
  user=${POSTGRES_USER:-postgres} PGPASSWORD=$POSTGRES_PASSWORD
  [ -z "$PGPASSWORD" ] && [ -r "$POSTGRES_PASSWORD_FILE" ] && PGPASSWORD=$(cat "$POSTGRES_PASSWORD_FILE")
  export PGPASSWORD
fi
# For Adminer, which has no other way to learn it.
[ "$action" = login ] && { printf '%s\n%s' "$user" "$PGPASSWORD"; exit; }
if [ "$action" = dump ]; then tool=pg_dump; else tool=psql; fi
command -v "$tool" >/dev/null 2>&1 || { echo "The program $tool is not installed here." >&2; exit 1; }
set -- --no-password
[ -n "$host" ] && set -- "$@" -h "$host" -p "$port"
[ -n "$user" ] && set -- "$@" -U "$user"
case $action in
  info)
    exec psql "$@" -X -q -A -t -F "$(printf '\t')" -v ON_ERROR_STOP=1 -d postgres -c "
      SELECT 'version', current_setting('server_version')
      UNION ALL SELECT 'most', current_setting('max_connections')
      UNION ALL SELECT 'Uptime', extract(epoch FROM now() - pg_postmaster_start_time())::bigint::text
      UNION ALL SELECT 'Threads_connected', count(*)::text FROM pg_stat_activity WHERE datname IS NOT NULL" -c "
      SELECT 'database', datname, CASE WHEN has_database_privilege(datname, 'CONNECT') THEN pg_database_size(datname) END
      FROM pg_database WHERE NOT datistemplate ORDER BY datname" ;;
  dump)
    exec pg_dump "$@" --clean --if-exists -d "$name" ;;
  load)
    exec psql "$@" -X -q -v ON_ERROR_STOP=1 -o /dev/null -d "$name" ;;
esac
