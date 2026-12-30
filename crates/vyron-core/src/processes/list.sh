cd /proc || exit 1
echo '==> clock <=='; echo "$$"
getconf CLK_TCK 2>/dev/null || echo 100
getconf PAGESIZE 2>/dev/null || echo 4096
cat uptime; grep '^MemTotal' meminfo
echo '==> owners <=='; stat -c '%u %n' [0-9]* 2>/dev/null
echo '==> stats <=='; cat [0-9]*/stat 2>/dev/null
head -c 2000 [0-9]*/cmdline 2>/dev/null
true
