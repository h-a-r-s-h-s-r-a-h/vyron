fail() { echo "Port $port of $host does not answer."; exit 1; }
if command -v nc >/dev/null 2>&1; then nc -z -w 5 "$host" "$port" || fail
elif command -v bash >/dev/null 2>&1 && command -v timeout >/dev/null 2>&1; then
  timeout 5 bash -c 'exec 3<>"/dev/tcp/$1/$2"' - "$host" "$port" || fail
else echo 'The server has neither nc nor bash.'; exit 1; fi
echo "Port $port of $host answers."
