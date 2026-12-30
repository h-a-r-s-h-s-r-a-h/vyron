# Runs beside the database: on the server or in its container. Only reads.
# Arguments: action, login, host, port, user, name. The password is in VYRON_PASSWORD.
login=$2 host=$3 port=$4 user=$5
fail() { printf '%s\n' "$1" >&2; exit 1; }
[ "$1" = info ] || fail "VYRON does not back up this kind of database."
if [ "$login" = container ]; then user=$MONGO_INITDB_ROOT_USERNAME VYRON_PASSWORD=$MONGO_INITDB_ROOT_PASSWORD; fi
[ -n "$host" ] || { host=127.0.0.1; port=27017; }
command -v mongosh >/dev/null 2>&1 || fail "The program mongosh is not installed here."
# The password stays in the environment, where the list of programs does not show it.
VYRON_USER=$user; export VYRON_USER VYRON_PASSWORD
said=$(mongosh --quiet --norc "mongodb://$host:$port/admin?directConnection=true&serverSelectionTimeoutMS=5000" --eval '
  if (process.env.VYRON_PASSWORD) db.auth(process.env.VYRON_USER, process.env.VYRON_PASSWORD);
  const s = db.serverStatus();
  print("version\t" + s.version); print("Uptime\t" + Math.round(s.uptime));
  print("Threads_connected\t" + s.connections.current); print("most\t" + (s.connections.current + s.connections.available));
  for (const d of db.adminCommand({ listDatabases: 1 }).databases) print("database\t" + d.name + "\t" + d.sizeOnDisk);
' 2>&1) || fail "$said"
case $said in *version*) printf '%s\n' "$said" ;; *) fail "$said" ;; esac
