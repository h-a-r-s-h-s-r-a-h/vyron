# Stops the Adminer on this port, and nothing else.
if [ "$way" = docker ]; then
  engine rm -f "vyron-adminer-$port" >/dev/null 2>&1
else
  for entry in /proc/[0-9]*; do
    if [ -O "$entry" ] && tr '\0' ' ' <"$entry/cmdline" 2>/dev/null | grep -q "php -S 127.0.0.1:$port -t .*/vyron/adminer-"; then
      kill "${entry#/proc/}" 2>/dev/null
    fi
  done
fi
true
