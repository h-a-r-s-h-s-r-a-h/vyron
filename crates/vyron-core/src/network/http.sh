if command -v curl >/dev/null 2>&1; then
  exec curl -g -sS -o /dev/null -D - --max-time 30 -w '
Name found after      %{time_namelookup} s
Connected after       %{time_connect} s
Encrypted after       %{time_appconnect} s
First byte after      %{time_starttransfer} s
Everything after      %{time_total} s
Size                  %{size_download} bytes
Address               %{remote_ip}
Next address          %{redirect_url}
' --proto '=http,https' -- "$url"
elif command -v wget >/dev/null 2>&1; then exec wget -S -T 30 -O /dev/null -- "$url"
else echo 'The server has neither curl nor wget.'; exit 1; fi
