umask 077
if [ -e "$file" ] && grep -q -x -F -e "$line" -- "$file"; then exit 0; fi
if [ ! -d "$home/.ssh" ]; then
  mkdir -- "$home/.ssh" || exit 1
  [ "$(id -u)" = 0 ] && chown "$user:" "$home/.ssh"
fi
new=no; [ -e "$file" ] || new=yes
# The last line of the file may have no end.
if [ -s "$file" ] && [ -n "$(tail -c 1 -- "$file")" ]; then echo >> "$file" || exit 1; fi
printf '%s\n' "$line" >> "$file" || exit 1
if [ "$new" = yes ] && [ "$(id -u)" = 0 ]; then chown "$user:" "$file"; fi
true
