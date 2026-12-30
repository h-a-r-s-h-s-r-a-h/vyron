# Expects: file. The last 50,000 lines of an access log, counted.
[ -r "$file" ] || { printf '%s: Permission denied\n' "$file" >&2; exit 1; }
{ case $file in *.gz) gzip -dc -- "$file" ;; *) cat -- "$file" ;; esac; } | tail -n 50000 | LC_ALL=C awk '
function json(name,  at, rest) {
  at = index($0, "\"" name "\":"); if (!at) return ""
  rest = substr($0, at + length(name) + 3)
  if (substr(rest, 1, 1) == "\"") { rest = substr(rest, 2); return substr(rest, 1, index(rest, "\"") - 1) }
  match(rest, /^[0-9.]+/); return substr(rest, 1, RLENGTH)
}
{
  if (substr($0, 1, 1) == "{") { code = json("status"); address = json("remote_ip"); path = json("uri"); time = "" }
  else {
    split($0, part, "\""); split(part[1], begin, " "); split(part[2], ask, " "); split(part[3], end, " ")
    code = end[1]; address = begin[1]; path = ask[2]; time = substr(begin[4], 2)
  }
  if (code !~ /^[1-5][0-9][0-9]$/) { other++; next }
  sub(/[?].*/, "", path); total++
  codes[code]++; addresses[address]++; paths[path]++
  if (code >= 500) broken[path]++
  if (code == 404) missing[path]++
  if (first == "") first = time
  last = time
}
END {
  printf "total\t%d\t\nother\t%d\t\nfirst\t0\t%s\nlast\t0\t%s\n", total, other, first, last
  for (key in codes) printf "status\t%d\t%s\n", codes[key], key
  for (key in addresses) printf "address\t%d\t%s\n", addresses[key], key
  for (key in paths) printf "path\t%d\t%s\n", paths[key], key
  for (key in broken) printf "broken\t%d\t%s\n", broken[key], key
  for (key in missing) printf "missing\t%d\t%s\n", missing[key], key
}' | sort -t "$(printf '\t')" -k1,1 -k2,2nr | awk -F '\t' '++seen[$1] <= 50'
