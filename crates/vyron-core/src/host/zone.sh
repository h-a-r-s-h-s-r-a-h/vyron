file=/usr/share/zoneinfo/$zone
[ -f "$file" ] || { echo 'This server does not know the time zone. The package tzdata may be missing.' >&2; exit 1; }
if command -v timedatectl >/dev/null 2>&1 && [ -d /run/systemd/system ]; then timedatectl set-timezone "$zone"
else ln -sf "$file" /etc/localtime && printf '%s\n' "$zone" > /etc/timezone; fi
