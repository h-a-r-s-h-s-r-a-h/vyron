umask 077
new="$file.vyron"
# A copy first: it has the owner and the rights of the file.
cp -p -- "$file" "$new" || exit 1
line=$line awk '{ own = $0; gsub(/^[ \t]+|[ \t\r]+$/, "", own); if (own != ENVIRON["line"]) print }' "$file" > "$new" \
  && mv -- "$new" "$file" || { rm -f -- "$new"; exit 1; }
