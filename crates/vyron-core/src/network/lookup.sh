echo "Asked through:"; grep '^nameserver' /etc/resolv.conf
echo
if command -v dig >/dev/null 2>&1; then
  if [ "$record" = PTR ]; then exec dig +noall +answer +comments -x "$host"; fi
  exec dig +noall +answer +comments "$host" "$record"
elif command -v host >/dev/null 2>&1; then exec host -t "$record" "$host"
elif command -v nslookup >/dev/null 2>&1; then exec nslookup "-type=$record" "$host"
elif [ "$record" = A ] || [ "$record" = AAAA ]; then exec getent ahosts "$host"
else echo 'The server has neither dig, host nor nslookup. Without them only A and AAAA work.'; exit 1; fi
