# Kilobytes per kind, only for what is there.
size() { du -s -k "$@" 2>/dev/null | awk '{ sum += $1 } END { print sum + 0 }'; }
for d in /var/cache/apt/archives /var/cache/dnf /var/cache/libdnf5 /var/cache/apk; do
  [ -d "$d" ] && { echo "packages $(size "$d")"; break; }
done
if command -v journalctl >/dev/null 2>&1; then
  kept=$(size /var/log/journal /run/log/journal)
  echo "journal $((kept > 102400 ? kept - 102400 : 0))"
fi
echo "logs $(find /var/log -xdev -type f \( -name '*.gz' -o -name '*.xz' -o -name '*.bz2' -o -name '*.zst' \) -exec stat -c %s {} + 2>/dev/null | awk '{ sum += $1 } END { printf "%d", sum / 1024 }')"
