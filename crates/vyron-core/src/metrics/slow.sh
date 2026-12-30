echo; echo '==> disks <=='
df -P -k -T -l 2>/dev/null || df -P -k -T 2>/dev/null || df -P -k 2>/dev/null
echo '==> inodes <=='
df -P -i -l 2>/dev/null || df -P -i 2>/dev/null
echo '==> states <=='
cat /proc/[0-9]*/stat 2>/dev/null | sed -n 's/^.*) \([ZD]\) .*/\1/p'
echo '==> page <=='; getconf PAGESIZE 2>/dev/null
true
