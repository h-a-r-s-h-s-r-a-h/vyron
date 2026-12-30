# Remote commands

Every command VYRON runs on a server is listed here, grouped by feature, in the exact form that is
tested on the Debian and Alpine rig servers. Nothing runs on a server that is not in this file.

**Status:** the rules and the portability table below were written during research (29 December 2026).
The per-feature sections are added by the milestone that builds each feature. A command appears here only
after it has run on both rig servers; anything still unverified is marked as such.

## Rules for every remote script

1. **POSIX `sh` only.** No bashisms: no arrays, no `[[ ]]`, no `local`, no `$'…'`, no process substitution,
   no `pipefail`. Scripts are checked by running them under BusyBox `ash` on the Alpine rig server.
2. **Sent on standard input.** The remote command line is literally `sh -s`. Nothing sensitive is ever part of a
   process argument list.
3. **One quoting function.** Every value that comes from the user or from the server (paths, names, branch names)
   goes through `quote()` in `crates/vyron-core/src/ssh/script.rs`: wrap in single quotes, replace each `'` with `'\''`.
   Values containing a NUL byte are rejected.
4. **`--` before path operands**, so a name starting with a dash is never read as an option.
5. **Validate** branch names, unit names, container ids and ports against strict patterns before use.
6. **Probe, then degrade.** A script checks for a tool with `command -v` and falls back, or reports that the tool is
   missing so the panel can hide itself and say why.
7. **Bounded output.** Listings are capped (`head -n`), and long streams are read in chunks.
8. **Secrets** travel only as environment variables set inside the standard-input script, or on the standard input
   of `sudo -S -p ''`. They are redacted from everything that is logged.
9. **Project commands** run in a PTY through the user's login + interactive shell, because version managers put
   tools on `PATH` only there.

## Portability: GNU tools versus BusyBox

Alpine ships BusyBox instead of the GNU tools, and OpenRC instead of systemd. These differences were read from the
usage text in the BusyBox source tree (`https://raw.githubusercontent.com/mirror/busybox/master/<file>`) and are
re-checked on the Alpine rig server as each script is written.

| Tool | Safe everywhere | Do not use | What VYRON does instead |
|---|---|---|---|
| `ps` | `-o pid,ppid,user,comm,stat,rss,vsz,etime,time,nice` | `--sort`, `%cpu`, `%mem`, `etimes`, `args` on BusyBox | Try the full form; on failure fall back to the BusyBox columns and compute CPU % from `/proc/<pid>/stat` deltas |
| `top` | `-b -n 1` | other flags | Used only as a last-resort fallback |
| `df` | `-P -k -T -i` | - | - |
| `du` | `-x -s -k -h -d N` | `--max-depth` | Always `-d N` |
| `grep` | `-E -F -r -i -n -c -l -o -q -v -w -m -A -B -C` | `-P`, `--include`, `--exclude-dir`, `--line-buffered` | Use `rg` when present; else `find … -exec grep` with pruned folders |
| `find` | `-xdev -maxdepth -mtime -mmin -newer -size -exec … + -print0` | `-printf`; `-size +100M` | Sizes always in `k` (`-size +102400k`); details via `stat -c` |
| `sort` | `-n -r -u -k -t` | `-h`, `-V` (missing in small builds) | Sort numbers in kilobytes with `-n` |
| `tail` | `-n -c -f` | `-F` (missing in small builds) | Try `-F`, fall back to `-f` |
| `stat` | `-c FMT` | long options | Always `-c` |
| `date` | `-u +%s`, `-d @epoch`, `-d 'YYYY-MM-DD hh:mm:ss'` | free text such as `yesterday` | Do date arithmetic on the laptop |
| `free`, `dmesg`, `who`, `uptime` | no flags | `free -h`, `dmesg -T`, `who -b`, `uptime -s` | Read `/proc/meminfo`, `/proc/uptime`; format on the laptop |
| `lsof` | nothing | every option | Read `/proc/<pid>/fd` directly |
| `timeout` | `timeout SECS CMD` | - | Timeouts are enforced by VYRON on the laptop as well |

Not available at all on a plain Alpine install: `ss` (use `netstat -tulpn`), `lsblk` and `findmnt` (read
`/proc/mounts` and `/sys/block`), `vmstat` (read `/proc/vmstat`), `systemctl`, `journalctl`, `timedatectl`,
`resolvectl` (use `rc-status`, `rc-service`, `rc-update`, `/var/log/messages` or `logread`, `/etc/resolv.conf`).

Available as BusyBox applets and therefore safe to rely on after a `command -v` check: `iostat`, `mpstat`, `pstree`,
`nproc`, `fallocate`, `flock`, `truncate`, `timeout`, `fuser`, `pgrep`, `pkill`, `netstat`, `logread`.

## Per-feature commands


| Feature | Section | Added in milestone |
|---|---|---|
| Look at the server | `ssh/probe.rs`: `uname`, `/etc/os-release`, `nproc`, `id`, `command -v` for each tool, `docker version`, `sudo -n true` | 2 |
| Files | `files/scripts.rs`: `mv`, `cp -a`, `rm -rf`, `ln -s`, `chmod`, `chown -h`, `stat`, `du -sk`, `find`, `rg` or `grep`, `tar`, `zip`, `cksum`, `sha256sum`. Listing and transfers use SFTP | 3 |
| Terminal | `core/stream.rs`: `cd -- <folder>`, the start command of the server, then `exec "$SHELL" -l`, in a PTY | 4 |
| Terminal sessions | `core/stream.rs`: `tmux list-sessions`, `screen -ls`; joined with `tmux attach-session`, `screen -x` | 4 |
| Git, looking | `git/read.rs`: `git status --porcelain=v2`, `for-each-ref`, `log`, `diff`, `show`, `blame`, `stash list`, `reflog`, `describe` | 5 |
| Git, changing | `git/mod.rs`: `checkout`, `branch`, `stash`, `clean`, `reset --hard`, `revert`, `commit`, `remote set-url`, `config --global --add safe.directory` | 5 |
| Git, network | `git/mod.rs` with the account from `git/account.rs`: `pull`, `fetch --all --prune --tags`, `push`, `clone`, `submodule update` | 5 |
| Commands of a project | `projects/run.rs`: `cd -- <folder>`, then your script, through `bash -lic` (or the shell of the server) in a PTY | 6 |
| Go back | `git reset --hard <commit>`, then the steps after the pull | 6 |
| Look for a project | `projects/detect.rs`: tests for files, `git symbolic-ref`, `grep` in `/etc/systemd/system` and `/etc/nginx`, `systemctl list-unit-files`, `pm2 jlist` | 6 |
| Health check | `projects/health.rs`: `curl -sS -g -i --max-time <n> -- <address>`, else `wget -S` | 6 |
| Compare env files | `projects/env.rs`: reads both files with `head -c` | 6 |
| Live values | `metrics/tick.sh`: `head` on files in `/proc`; every 10 s also `metrics/slow.sh`: `df -P -k -T -l`, `df -P -i -l`, `/proc/*/stat` | 7 |
| About the server | `metrics/facts.sh`: `ip -o addr`, `who`, `apt list --upgradable` or `dnf -C check-update` or `apk version`, `needs-restarting -r`, `systemctl list-units --failed` | 7 |
| What happened at a spike | `journalctl -p warning --since -3min` or `dmesg`; for memory `journalctl -k` | 7 |
| Programs | `processes/list.sh`: `/proc/*/stat`, `/proc/*/cmdline`, `stat`, `getconf`; `detail.sh` for one of them | 7 |
| Signal, priority | `processes/check.sh`, then `kill -s <signal> <pid>` or `renice <n> -p <pid>` | 7 |
| Open ports | `processes/ports.sh`: `ss -tulpn`, else `netstat -tulpn` | 7 |
| Docker, looking | `docker/list.sh`: `docker ps -a`, `docker inspect`; `docker stats --no-stream`, `images`, `volume ls`, `network ls`, `system df`, `top`, `compose config -q`; `docker/find.sh`: `find` for compose files | 8 |
| Containers | `docker/mod.rs`: `docker start, stop, restart, pause, unpause, kill, rm, rename, update, cp`, `logs` for saving | 8 |
| Images, volumes, networks | `docker/mod.rs`: `rmi`, `volume create, rm`, `network create, rm, connect, disconnect`, `… prune -f` | 8 |
| Stacks, logs, events | `docker/stream.rs`: `docker compose -f <files> up, down, stop, restart, pull, build, logs`; `docker logs`, `events`, `pull` | 8 |
| Shell in a container | `docker exec -it <id> sh -c …`, which starts `bash` or else `sh` | 8 |
| Fetch a web address | `transfer/mod.rs`: `curl -fsSL --proto '=http,https'`, else `wget -q` | 3 |
| Install a login key | `core/session.rs`: appends one line to `~/.ssh/authorized_keys`, sets modes 700 and 600 | 2 |
| Find databases | `databases/find.sh`: reads `/proc/net/tcp` and socket files; `docker ps`, `docker container inspect` | 9 |
| Look at, back up, restore a database | `databases/mysql.sh`: `mysql`, `mysqldump`; `databases/postgres.sh`: `psql`, `pg_dump`; on the server or through `docker exec -i`. The password is only in the environment | 9 |
| Adminer | `databases/adminer.sh`: `docker run --rm --network host … adminer:6.3.4 php -S 127.0.0.1:<port>`, or `php -S` with the file in `~/.cache/vyron/`, checked by SHA-256. `databases/end.sh` stops it | 9 |
| Tunnels | none: they are part of the SSH connection | 9 |
| Services | `services/list.sh`: `systemctl list-units, list-unit-files, show`, `rc-status`, `rc-update show`, `service --status-all`; `detail.sh`: `systemctl status, cat`; `services/mod.rs`: `systemctl start, stop, …` | 10 |
| Supervisor, PM2 | `supervisorctl status, start, stop, restart, update`; `services/pm2.sh`: `pm2 jlist, restart, save, …` | 10 |
| Logs | `logs/follow.sh`: `tail -F`, `journalctl -f`, `dmesg`, `supervisorctl tail`; `logs/search.sh`: `grep` through `gzip`, `xz`, `bzip2`, `zstd`; `logs/common.sh`: `stat` | 10 |
| Web servers | `web/list.sh`: reads the folders of sites, `nginx -v`, …; `web/tools.sh`: `nginx -t`, `apachectl configtest`, `caddy validate`, `php-fpm -t`, `sshd -t`, then the reload; `web/show.sh`: `nginx -T`, `apachectl -S`, `sshd -T`; `web/switch.sh`: the link in `sites-enabled` | 11 |
| Certificates | `web/certificates.sh`: `openssl x509`; `web/served.sh`: `openssl s_client -connect`; `certbot renew`, with `--dry-run` for a try | 11 |
| Cron | `cron/list.sh`: `crontab -l`, `/etc/crontab`, `/etc/cron.d`; `cron/save.sh`: `crontab -` | 11 |
| Firewall | `firewall/read.sh`: `ufw status`, `firewall-cmd --list-…`, `iptables -S`, `nft list ruleset`; `firewall/mod.rs`: the changes | 11 |
| Updates, power | `packages/list.sh`: `apt list --upgradable`, `dnf check-update`, `apk version -l`, `needrestart -b`; `apt-get update`; `systemctl reboot, poweroff`, else `/sbin/reboot`, `shutdown` | 11 |
| Snippets | your own text, with each value quoted | 11 |
| Network | `network/look.sh`: `ip -br addr`, `ip route`, `/etc/resolv.conf`; `ping -c 5`; `trace.sh`: `traceroute`, `tracepath`, `mtr`; `lookup.sh`: `dig`, `host`, `nslookup`, `getent`; `port.sh`: `nc -z`; `http.sh`: `curl -w`, `wget -S` | 12 |
| Disks | `disks/list.sh`: `df`, `/proc/mounts`, `/proc/swaps`, `/proc/*/fd`, `lsblk`, `fdisk -l`, `findmnt --verify`; `largest.sh`: `du`, `find`; `waste.sh`; `apt-get clean`, `dnf clean packages`, `journalctl --vacuum-size=100M` | 12 |
| Users | `users/list.sh`: `/etc/passwd`, `/etc/group`, `/etc/shadow` (only whether locked or expired; the hash never leaves the server); `sessions.sh`: `/proc`, `who`; `end.sh`: `kill`; `logins.sh`: `last`, `lastb`; `add.sh`, `remove.sh`: `authorized_keys` | 12 |
| Security | `security/check.sh`: `sshd -T`, `ss`, `find` for secrets, `visudo -c`, `dmesg`; `fail2ban-client status, set … banip, unbanip` | 12 |
| Name, time, tools | `host/look.sh`: `timedatectl show`, `chronyc tracking`; `name.sh`: `hostnamectl`; `zone.sh`: `timedatectl set-timezone` or the link `/etc/localtime`; `runtimes.sh`: `--version` of each tool in a login shell | 12 |
| Count visits | `logs/summary.sh`: `awk`, `sort` | 12 |
| Find and replace | `grep -l -F` in `files/scripts.rs`, then each file is saved as by the editor | 12 |
| Copy to another server | `sync/list.sh`: `find … -exec stat`; `sync/send.sh`: `tar -c` through `dd`; on the other side `tar -x -o` | 12 |
| Redis, MongoDB | `databases/redis.sh`: `redis-cli INFO`; `mongo.sh`: `mongosh --eval`. The password is only in the environment | 12 |
