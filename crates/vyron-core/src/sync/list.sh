# Expects: folder, names as arguments. Lines: rights in hex, size, time, path from the folder.
cd -- "$folder" || exit 1
nl='
'
echo '==> entries <=='
for name; do
  [ -e "./$name" ] || [ -L "./$name" ] || continue
  find "./$name" ! -name "*$nl*" \( -type f -o -type d -o -type l \) -exec stat -c '%f|%s|%Y|%n' {} +
done
echo '==> odd <=='
for name; do
  [ -e "./$name" ] || continue
  find "./$name" -name "*$nl*" -exec echo x \; -prune
done | grep -c x
true
