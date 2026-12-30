PATH="$PATH:/usr/sbin:/sbin"; LC_ALL=C; export PATH LC_ALL
has() { command -v "$1" >/dev/null 2>&1; }
echo '==> sizes <=='; df -P -k 2>/dev/null
echo '==> mounts <=='; grep -v -E '^(tmpfs|devtmpfs|shm|udev|none|overlay /var/lib/docker)' /proc/mounts
echo '==> swap <=='; cat /proc/swaps 2>/dev/null
echo '==> devices <=='
if has lsblk; then lsblk -o NAME,SIZE,TYPE,FSTYPE,MOUNTPOINT,LABEL,UUID 2>/dev/null; else blkid 2>/dev/null; fi
if [ "$(id -u)" = 0 ]; then echo '==> partitions <=='; fdisk -l 2>/dev/null; fi
if has findmnt && findmnt --help 2>&1 | grep -q -- --verify; then
  echo '==> fstab <=='; said=$(findmnt --verify 2>&1) || printf '%s\n' "$said"
fi
echo '==> held <=='
for fd in /proc/[0-9]*/fd/*; do
  to=$(readlink "$fd" 2>/dev/null) || continue
  case $to in /memfd:* | /dev/* | /SYSV*) continue ;; /*' (deleted)') ;; *) continue ;; esac
  size=$(stat -L -c %s "$fd" 2>/dev/null) || continue
  [ "$size" -ge 1048576 ] || continue
  pid=${fd#/proc/}; pid=${pid%%/*}
  printf '%s|%s|%s|%s\n' "$pid" "$size" "$(cat "/proc/$pid/comm" 2>/dev/null)" "$to"
done
true
