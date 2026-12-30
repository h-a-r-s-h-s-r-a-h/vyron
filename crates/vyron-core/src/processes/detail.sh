cd "/proc/$pid" 2>/dev/null || exit 81
echo '==> folder <=='; readlink cwd 2>/dev/null
echo '==> program <=='; readlink exe 2>/dev/null
echo '==> limits <=='; grep '^Max ' limits 2>/dev/null
echo '==> files <=='; ls fd >/dev/null 2>&1 && ls fd | wc -l
echo '==> groups <=='; cat cgroup 2>/dev/null
echo '==> environment <=='; tr '\n\000' ' \n' 2>/dev/null <environ | sed 's/=.*//'
true
