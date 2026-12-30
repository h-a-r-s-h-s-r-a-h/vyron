# Expects: folder, list. Sends one block for each line it reads, so that a slow receiver never
# makes this connection wait.
cd -- "$folder" || exit 1
exec 3>&1 4<&0
printf '%s\n' "$list" | { tar --no-recursion -cf - -T - || echo 'tar failed' >&2; } | {
  while read -r _ <&4; do
    said=$( { dd bs=65536 count=64 iflag=fullblock >&3; } 2>&1 )
    case $said in 0+0*) exit 0 ;; [0-9]*) ;; *) printf '%s\n' "$said" >&2; exit 1 ;; esac
  done
}
