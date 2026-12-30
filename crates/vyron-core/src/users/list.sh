if command -v getent >/dev/null 2>&1; then read_all() { getent "$1"; }; else read_all() { cat "/etc/$1"; }; fi
echo '==> users <=='; read_all passwd
echo '==> groups <=='; read_all group
# Never the password itself: only whether there is one, and the day the account ends.
[ -r /etc/shadow ] && { echo '==> shadow <=='; awk -F: '{ print $1 ":" substr($2, 1, 1) ":" $8 }' /etc/shadow; }
echo '==> today <=='; echo "$(($(date +%s) / 86400))"
