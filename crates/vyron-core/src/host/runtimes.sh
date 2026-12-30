t() {
  p=$(command -v "$1" 2>/dev/null) || return
  n=$1; shift
  printf "vyron-tool|%s|%s|%s\n" "$n" "$p" "$("$n" "$@" 2>&1 | grep -m 1 "[0-9]")"
}
t node --version; t npm --version; t pnpm --version; t yarn --version; t bun --version; t deno --version
t php --version; t composer --version --no-ansi
t python3 --version; t pip3 --version; t uv --version
t ruby --version; t bundle --version; t java -version; t go version; t rustc --version; t dotnet --version
t docker --version; t podman --version; t git --version
t mysql --version; t mariadb --version; t psql --version; t redis-cli --version; t mongosh --version
t nginx -v; t caddy version
for d in "${NVM_DIR:-$HOME/.nvm}"/versions/node/v*; do
  [ -d "$d" ] && printf "vyron-tool|node (nvm)|%s|%s\n" "$d" "${d##*/}"
done
true
