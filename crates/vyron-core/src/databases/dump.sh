command -v gzip >/dev/null 2>&1 || { echo 'gzip is not installed on this server.' >&2; exit 1; }
# The status of the first program in a pipe would be lost.
exec 4>&1
status=$( { { beside dump 3>&- 4>&-; echo $? >&3; } | gzip -c >&4 3>&-; } 3>&1 )
exit "$status"
