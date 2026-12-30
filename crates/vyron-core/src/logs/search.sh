# Expects: file, words, lines. Looks through the file and its older versions, oldest first.
[ -e "$file" ] || { printf '%s: No such file\n' "$file"; exit 1; }
{ [ -r "$file" ] && [ -r "${file%/*}/" ]; } || { printf '%s: Permission denied\n' "$file"; exit 1; }
any=no
content() {
  case $1 in
    *.gz) gzip -dc -- "$1" ;;
    *.xz) xz -dc -- "$1" ;;
    *.bz2) bzip2 -dc -- "$1" ;;
    *.zst) zstd -dc -- "$1" ;;
    *) cat -- "$1" ;;
  esac
}
ls -tr -- "$file" "$file".* "$file"-* 2>/dev/null | {
  while IFS= read -r part; do
    [ -f "$part" ] || continue
    [ -r "$part" ] || { printf '%s: Permission denied\n' "$part"; continue; }
    found=$(content "$part" 2>&1 | grep -a -i -F -e "$words" | tail -n "$lines")
    [ -n "$found" ] && { any=yes; printf '==> %s <==\n%s\n' "$part" "$found"; }
  done
  [ "$any" = yes ] || echo 'Nothing was found.'
}
