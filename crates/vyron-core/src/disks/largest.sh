# Expects: p. Stays on the disk of that folder.
[ -d "$p" ] || { echo "No such folder: $p" >&2; exit 1; }
echo '==> folders <=='
exec 3>&1
refused=$({ du -x -k -d 1 "$p/" | sort -rn | head -n 200 >&3; } 2>&1 | grep -c 'ermission denied')
echo '==> here <=='
find "$p/" -mindepth 1 -maxdepth 1 -type f -exec stat -c '%s %n' {} + 2>/dev/null | sort -rn | head -n 200
echo '==> files <=='
find "$p/" -xdev -type f -size +10240k -exec stat -c '%s %n' {} + 2>/dev/null | sort -rn | head -n 100
echo '==> hidden <=='; echo "$refused"
