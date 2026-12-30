# Expects: way (docker or php), port, hex (the port as /proc writes it), file_sum, source.
fail() { printf '%s\n' "$1" >&2; exit 1; }
# Addresses that listen on the port, one per line.
listeners() {
  cat /proc/net/tcp /proc/net/tcp6 2>/dev/null | while read -r _ local _ state _; do
    [ "$state" = 0A ] && [ "${local##*:}" = "$hex" ] && printf '%s\n' "${local%:*}"
  done
}
[ -z "$(listeners)" ] || exit 98
if [ "$way" = docker ]; then
  name=vyron-adminer-$port
  # Ends by itself after a day, should nobody be there to stop it.
  engine run -d --rm --name "$name" --label vyron.adminer=1 --network host --cap-drop ALL \
    --security-opt no-new-privileges "$image" \
    timeout 86400 php -S "127.0.0.1:$port" -t /var/www/html >/dev/null || exit 1
  end() { engine rm -f "$name" >/dev/null 2>&1; }
  alive() { [ -n "$(engine ps -q --filter "name=^$name\$")" ]; }
else
  command -v php >/dev/null 2>&1 || fail 'PHP is not installed on this server.'
  modules=$(php -m 2>/dev/null)
  has() { printf '%s\n' "$modules" | grep -qix "$1"; }
  has session || fail 'PHP on this server lacks the extension session.'
  case $engine_name in
    mysql) has mysqli || has pdo_mysql || fail 'PHP on this server lacks the extension mysqli.' ;;
    postgres) has pgsql || has pdo_pgsql || fail 'PHP on this server lacks the extension pgsql.' ;;
  esac
  umask 077
  folder=${XDG_CACHE_HOME:-$HOME/.cache}/vyron/adminer-$version
  mkdir -p -- "$folder" || exit 1
  fits() { [ "$(sha256sum <"$1" 2>/dev/null | cut -d ' ' -f 1)" = "$file_sum" ]; }
  if ! fits "$folder/index.php"; then
    if command -v curl >/dev/null 2>&1; then curl -fsSL --proto '=https' -o "$folder/part" "$source"
    else wget -q -O "$folder/part" "$source"; fi || fail 'Adminer could not be downloaded to this server.'
    fits "$folder/part" || { rm -f -- "$folder/part"; fail 'The downloaded Adminer is not the expected file.'; }
    mv -f -- "$folder/part" "$folder/index.php" || exit 1
  fi
  if command -v timeout >/dev/null 2>&1; then limit='timeout 86400'; else limit=; fi
  $limit php -S "127.0.0.1:$port" -t "$folder" >/dev/null 2>&1 </dev/null &
  process=$!
  end() { kill "$process" 2>/dev/null; }
  alive() { kill -0 "$process" 2>/dev/null; }
fi
tries=0
until found=$(listeners); [ -n "$found" ]; do
  tries=$((tries + 1))
  if [ "$tries" -gt 100 ] || ! alive; then end; fail 'Adminer did not start.'; fi
  sleep 0.1 2>/dev/null || sleep 1
done
# 127.0.0.1 and nothing else, or it would be open to the network.
if [ "$found" != 0100007F ]; then end; fail 'Adminer was reachable from outside and was stopped.'; fi
