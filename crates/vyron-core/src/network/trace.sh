if command -v traceroute >/dev/null 2>&1; then exec traceroute -w 2 -m 20 "$host"
elif command -v tracepath >/dev/null 2>&1; then exec tracepath -m 20 "$host"
elif command -v mtr >/dev/null 2>&1; then exec mtr -r -c 3 "$host"
else echo 'The server has neither traceroute, tracepath nor mtr. Install one of them.'; exit 1; fi
