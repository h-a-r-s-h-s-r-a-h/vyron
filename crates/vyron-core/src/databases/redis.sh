# Runs beside the database: on the server or in its container. Only reads.
# Arguments: action, login, host, port, user, name. The password is in REDISCLI_AUTH.
login=$2 host=$3 port=$4 user=$5
fail() { printf '%s\n' "$1" >&2; exit 1; }
[ "$1" = info ] || fail "VYRON does not back up this kind of database."
if [ "$login" = container ]; then REDISCLI_AUTH=${REDIS_PASSWORD:-$VALKEY_PASSWORD}; fi
if [ -n "$REDISCLI_AUTH" ]; then export REDISCLI_AUTH; else unset REDISCLI_AUTH; fi
for client in redis-cli valkey-cli none; do command -v "$client" >/dev/null 2>&1 && break; done
[ "$client" = none ] && fail "The program redis-cli is not installed here."
set --
[ -n "$host" ] && set -- -h "$host" -p "$port"
# Before Redis 6 there were no users, only the password of what is now "default".
[ -n "$user" ] && [ "$user" != default ] && set -- "$@" --user "$user"
said=$("$client" "$@" --no-auth-warning INFO 2>&1)
case $said in *redis_version:*) ;; *) fail "$said" ;; esac
printf '%s\n' "$said" | tr -d '\r' | awk -F: '
  $1 == "redis_version" { version = $2 } $1 == "valkey_version" { version = "Valkey " $2 }
  $1 == "uptime_in_seconds" { print "Uptime\t" $2 } $1 == "connected_clients" { print "Threads_connected\t" $2 }
  $1 == "maxclients" { print "most\t" $2 } $1 == "used_memory" { memory = $2 }
  $1 ~ /^db[0-9]+$/ { split($2, part, /[=,]/); rows = rows "database\t" $1 ", " part[2] " keys\n" }
  END { print "version\t" version; print "database\tAll of it, in memory\t" memory; printf "%s", rows }'
