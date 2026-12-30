# The backup is on standard input. PostgreSQL takes it whole or not at all: without the last
# line it forgets everything.
feed() {
  [ "$engine_name" = postgres ] && printf 'BEGIN;\n'
  if [ "$zipped" = yes ]; then
    gzip -dc || return
    if [ "$engine_name" = postgres ]; then printf '\nCOMMIT;\n'; fi
  else
    cat
  fi
}
exec 4>&1
said=$( { { feed 4>&-; echo "feed=$?" >&3; } | { beside load 3>&- >&4 4>&-; echo "load=$?" >&3; }; } 3>&1 )
case $said in *load=0*) ;; *) exit 1 ;; esac
case $said in
  *feed=0*) ;;
  *) echo 'The backup file is damaged or did not arrive completely.' >&2; exit 1 ;;
esac
