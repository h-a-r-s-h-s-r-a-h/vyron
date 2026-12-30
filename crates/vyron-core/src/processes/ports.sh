PATH="$PATH:/usr/sbin:/sbin"
if command -v ss >/dev/null 2>&1; then echo ss; ss -tulpn 2>/dev/null
elif command -v netstat >/dev/null 2>&1; then echo netstat; netstat -tulpn 2>/dev/null
else exit 83; fi
