# Version managers put pm2 on the path of interactive shells only.
if ! command -v pm2 >/dev/null 2>&1; then
  found=$(bash -lic 'command -v pm2' 2>/dev/null </dev/null | tail -n 1)
  case $found in /*) PATH="${found%/*}:$PATH" ;; *) echo 'pm2 was not found.' >&2; exit 127 ;; esac
fi
