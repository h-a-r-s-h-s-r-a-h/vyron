# Expects: the files as arguments, lines, follow. A folder stands for its newest file.
exec 2>&1
count=$#
while [ "$count" -gt 0 ]; do
  file=$1
  shift
  count=$((count - 1))
  if [ -d "$file" ]; then
    newest=$(ls -t -- "$file" 2>/dev/null | while IFS= read -r name; do
      [ -f "$file/$name" ] && { printf '%s\n' "$name"; break; }
    done)
    [ -n "$newest" ] || { printf '%s: There is no file in this folder.\n' "$file"; exit 1; }
    file=$file/$newest
  fi
  # tail would wait for these without an end.
  [ -e "$file" ] || { printf '%s: No such file\n' "$file"; exit 1; }
  [ -r "$file" ] || { printf '%s: Permission denied\n' "$file"; exit 1; }
  set -- "$@" "$file"
done
if [ "$lines" = all ]; then exec cat -- "$@"; fi
if [ "$follow" = yes ]; then exec tail -n "$lines" -F -- "$@"; fi
exec tail -n "$lines" -- "$@"
