# Expects: host, port, address.
command -v openssl >/dev/null 2>&1 || { echo 'openssl is not installed on this server.' >&2; exit 1; }
if command -v timeout >/dev/null 2>&1; then limit='timeout 15'; else limit=; fi
said=$($limit openssl s_client -connect "$address:$port" -servername "$host" </dev/null 2>&1)
case $said in
  *'BEGIN CERTIFICATE'*) ;;
  *) printf '%s\n' "$said" | head -n 5 >&2; exit 1 ;;
esac
printf '==> served <==\n'
printf '%s\n' "$said" | openssl x509 -noout -enddate -subject -issuer -ext subjectAltName
printf '%s\n' "$said" | sed -n 's/^ *Verify return code: /verify=/p' | head -n 1
