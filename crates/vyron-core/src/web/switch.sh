# Expects: path, on. Tests the change, takes it back when the test fails, and reloads.
name=${path##*/}
case $path in
  */sites-available/*)
    folder=${path%/sites-available/*}/sites-enabled
    old=
    for l in "$folder"/*; do [ "$l" -ef "$path" ] && old=$l; done
    if [ "$on" = yes ]; then
      [ -z "$old" ] || exit 0
      ln -s "$path" "$folder/$name" || exit
      undo() { rm -f -- "$folder/$name"; }
    else
      [ -n "$old" ] || exit 0
      [ -L "$old" ] || { echo 'This site is not a link and stays.' >&2; exit 1; }
      target=$(readlink -- "$old")
      rm -f -- "$old" || exit
      undo() { ln -s "$target" "$old"; }
    fi ;;
  *.conf.disabled)
    [ "$on" = yes ] || exit 0
    [ ! -e "${path%.disabled}" ] || { echo 'A file with this name is already there.' >&2; exit 1; }
    mv -- "$path" "${path%.disabled}" || exit
    undo() { mv -- "${path%.disabled}" "$path"; } ;;
  *.conf)
    [ "$on" = no ] || exit 0
    mv -- "$path" "$path.disabled" || exit
    undo() { mv -- "$path.disabled" "$path"; } ;;
  *) echo 'This file cannot be switched.' >&2; exit 1 ;;
esac
check || { undo; exit 95; }
again
