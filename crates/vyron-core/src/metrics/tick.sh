head -n 2000 /proc/uptime /proc/stat /proc/meminfo /proc/loadavg /proc/vmstat /proc/diskstats /proc/net/dev \
  /proc/net/snmp /proc/net/netstat /proc/pressure/cpu /proc/pressure/memory /proc/pressure/io \
  /proc/sys/fs/file-nr /proc/sys/kernel/pid_max /proc/sys/net/netfilter/nf_conntrack_count \
  /proc/sys/net/netfilter/nf_conntrack_max /proc/mdstat 2>/dev/null
