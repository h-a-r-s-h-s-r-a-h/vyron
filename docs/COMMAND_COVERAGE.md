# Command coverage

**Goal:** every command a server owner uses weekly has a path in the VYRON interface. Rare or dangerous
low-level commands may stay in the terminal, which is always one click away.

One row per command. "Where" names the panel and the action. "M" is the milestone that builds it
(see `docs/PROGRESS.md`). A row that says **Terminal only** gives the reason.

**Status of this file:** written during research (29 December 2026), before the features exist.
When a milestone is finished, its rows are checked against the real interface and the "Built" column is set to `yes`.
Until then "Built" is empty, which means *planned, not yet available*.

Sources for the commands added beyond the brief's seed list: man pages on <https://man7.org>,
<https://manpages.debian.org>, the BusyBox source tree, and the official documentation of each tool
(the links are in `docs/RESEARCH.md` and `docs/STACKS.md`).

## How to use this file

- **Looking for a command?** Search this page for it; the row tells you which button does the same thing.
- **Adding a feature?** Add or update its rows here in the same commit.
- **Found a command people use that is missing?** Add a row. If VYRON does not cover it, also add a candidate to `docs/RESEARCH.md`.

## Files

| Command | Where in VYRON | M | Built |
|---|---|---|---|
| `ls`, `tree` | Files: lazy tree and details list | 3 | yes |
| `cd`, `pwd` | Files: breadcrumbs and path bar (paste any path); "Copy path" | 3 | yes |
| `cp`, `mv` | Files: copy / cut / paste, duplicate, drag to move, rename (F2) | 3 | yes |
| `rm` | Files: Delete (to trash), Shift+Delete (permanent, confirmed), Empty trash | 3 | yes |
| `mkdir`, `touch` | Files: New folder, New file | 3 | yes |
| `ln -s` | Files: New link; Properties shows the link target | 3 | yes |
| `chmod`, `chown`, `chgrp` | Files: Properties, permission editor (checkboxes and octal), owner and group (sudo) | 3 | yes |
| `stat`, `file` | Files: Properties (size, times, type, mode, owner) | 3 | yes |
| `find` (by name) | Files: Search by name | 3 | yes |
| `grep -r`, `rg` | Files: Search in contents | 3 | yes |
| `locate` | Terminal only: needs an index database on the server; search by name covers the need | - | |
| `du` | Files: Folder size on demand; More → Disks: What is large (largest folders) | 3, 12 | yes |
| `du -xsh /* \| sort -h` | More → Disks: What is large | 12 | yes |
| `find / -xdev -type f -size +102400k` | More → Disks: What is large | 12 | yes |
| `df`, `df -i` | Overview: disk tiles (space and inodes) | 7 | yes |
| `tar`, `gzip`, `zip`, `unzip` | Files: Archive, Extract | 3 | yes |
| `rsync` | Files: Copy to another server (compares first) | 12 | yes |
| `scp` | Files: upload and download (drag and drop, transfer queue) | 3 | yes |
| `wget`, `curl -O` | Files: Fetch URL to this folder | 12 | yes |
| `diff` | Editor: Compare (with the server copy, with a saved version, or two remote files) | 3, 12 | yes |
| `sha256sum`, `md5sum` | Files: Properties → Checksums; optional verification after transfer | 3, 12 | yes |
| `head`, `tail`, `wc` | Editor (opens the file); Logs viewer for large files | 3, 10 | yes |
| `lsattr`, `chattr` | Terminal only: rare; changing these flags can make files impossible to manage | - | |

## Text

| Command | Where in VYRON | M | Built |
|---|---|---|---|
| `cat`, `less` | Editor (read-only above 5 MB); Logs viewer | 3, 10 | yes |
| `nano`, `vim` | Editor; both also work in the terminal | 3, 4 | |
| `grep`, `zgrep` | Files: Search in contents; Logs: filter and "Search rotated logs" | 3, 10 | yes |
| `sed` (replace across files) | Files: Find and replace across files, with a preview of every change | 12 | yes |
| `awk`, `sort`, `uniq` | Used inside VYRON's own reports (access-log summary, disk analyser). As free-form tools: Terminal only | 12 | yes |

## Processes

| Command | Where in VYRON | M | Built |
|---|---|---|---|
| `ps`, `top`, `htop` | Overview → Processes table (sort, filter) | 7 | yes |
| `ps aux --sort=-%mem` | Processes: sort by memory or CPU | 7 | yes |
| `kill`, `pkill`, `killall` | Processes: Terminate, Kill, signal picker (confirmed) | 7 | yes |
| `nice`, `renice` | Processes: Change priority | 7 | yes |
| `nohup` | Server start-up command (for example tmux attach). As a general tool: Terminal only | 4 | yes |
| `tmux ls`, `screen -ls` | Terminal: "Sessions on this server" → attach, when tmux or screen exists | 4 | yes |
| `lsof` | Processes: detail (open-file count against the limit); Ports: owning process | 7 | yes |
| `lsof +L1` | More → Disks: Deleted files that still take room | 12 | yes |
| `uptime`, `free`, `free -h` | Overview tiles and header chips | 7 | yes |
| `vmstat`, `iostat`, `mpstat` | Overview: CPU split, memory, swap rates, disk I/O charts | 7 | yes |
| `cat /proc/pressure/*` | Overview: Pressure tile (hidden when the kernel lacks it) | 7 | yes |
| `dmesg \| grep -i oom` | Overview: Out-of-memory kills | 7 | yes |
| `cat /proc/<pid>/limits`, `ulimit -n` | Processes: detail | 7 | yes |
| `ps -eo stat,ppid,pid,comm \| awk '$1 ~ /^Z/'` | Overview: zombie count; Processes: state filter | 7 | yes |
| `pidstat`, `iotop`, `sar` | Terminal only: need extra packages and root; the Overview covers the common questions | - | |
| `strace -p` | Terminal only: needs a package and root, and can slow the traced process badly | - | |
| `watch` | Not needed: panels refresh by themselves. Otherwise Terminal | - | |

## Network

| Command | Where in VYRON | M | Built |
|---|---|---|---|
| `ip addr`, `hostname -I` | Overview: Server facts (addresses) | 7 | yes |
| `ip route` | More → Network: routes | 12 | yes |
| `ip -s link` | Overview: interface errors and drops | 7 | yes |
| `ss -tulpn`, `netstat -tulpn` | Overview → Ports (listening ports and owning process) | 7 | yes |
| `ss -s` | Overview: connection totals | 7 | yes |
| `fuser 8080/tcp` | Ports: "What is using this port?" with Terminate | 7 | yes |
| `ping` | More → Network: Ping | 12 | yes |
| `traceroute` | More → Network: Trace route | 12 | yes |
| `dig`, `nslookup`, `getent hosts` | More → Network: DNS lookup (also shows the resolvers in use) | 12 | yes |
| `resolvectl status`, `/etc/resolv.conf` | More → Network: DNS lookup → resolvers | 12 | yes |
| `curl -I`, `curl -w` timing | More → Network: HTTP check with a timing breakdown | 12 | yes |
| `nc -zv` | More → Network: Port check | 12 | yes |
| `hostname` | Overview: Server facts; More → System: change hostname | 7, 12 | yes |
| `/etc/hosts` | More → Network: open hosts file in the editor (sudo) | 12 | yes |
| `iptables -L`, `nft list ruleset` | More → Firewall: raw rules, read-only | 11 | yes |
| `tcpdump` | Terminal only: needs a package and root; its output is only useful live | - | |

## Disks

| Command | Where in VYRON | M | Built |
|---|---|---|---|
| `lsblk`, `blkid` | More → Disks: block devices | 12 | yes |
| `mount`, `findmnt` | More → Disks: mounts | 12 | yes |
| `findmnt --verify` | More → Disks: "Check fstab" (when available) | 12 | yes |
| `swapon`, `/proc/swaps` | More → Disks: swap; Overview: swap tile | 7, 12 | yes |
| `/etc/fstab` | More → Disks: open in the editor (sudo) | 12 | yes |
| `umount` | Terminal only: unmounting the wrong thing takes a server down | - | |
| `fdisk -l` | More → Disks: partition tables, read-only | 12 | yes |
| `fallocate`, `mkswap` (swap file) | Terminal only for v1 (roadmap): a persistent system change | - | |

## Users and access

| Command | Where in VYRON | M | Built |
|---|---|---|---|
| `whoami`, `id`, `groups` | Workspace header (user); More → Users: details | 2, 12 | yes |
| `who`, `w` | Overview: logged-in users; More → Users: active sessions (with disconnect) | 7, 12 | yes |
| `last`, `lastb`, `lastlog` | More → Users: recent and failed logins | 12 | yes |
| `last reboot`, `who -b` | Overview: uptime and boot time | 7 | yes |
| `authorized_keys` | More → Users: keys (list with fingerprints, add, remove); server key helper | 2, 12 | yes |
| `ssh-keygen -lf` | Shown as fingerprints in the keys list and host-key dialogs | 2, 12 | yes |
| `chage -l`, `passwd -S` | More → Users: account status (locked, expired) | 12 | yes |
| `sshd -T`, `sshd -t` | More → Security: Check-up: effective SSH settings; "Test SSH config" | 12 | yes |
| `visudo -c` | More → Security: Check-up: sudoers syntax | 12 | yes |
| `useradd`, `usermod`, `userdel`, `passwd` | Terminal only: account changes are rare and a mistake locks people out. Users are listed read-only | - | |
| `faillock` | Terminal only: exists only on some systems | - | |

## Packages

| Command | Where in VYRON | M | Built |
|---|---|---|---|
| `apt list --upgradable`, `dnf check-update`, `apk list -u` | More → Packages: pending updates, security first | 11 | yes |
| `apt upgrade`, `dnf upgrade`, `apk upgrade` | More → Packages: Update (runs in a terminal tab you can watch) | 11 | yes |
| `dnf updateinfo list --security` | More → Packages: security updates | 11 | yes |
| unattended-upgrades / `dnf-automatic` status | More → Packages: automatic updates on or off | 11 | yes |
| `needrestart -b`, `dnf needs-restarting` | More → Packages: reboot or service restarts needed | 11 | yes |
| `apt-get clean`, `dnf clean all`, `apk cache clean` | More → Disks: Make room | 12 | yes |
| `apt install`, `remove`, `search`; `snap` | Terminal only: installing software is a deliberate act with prompts; VYRON opens the terminal for it | - | |
| `apt-mark hold`, `dnf versionlock` | Terminal only for v1 (roadmap) | - | |

## Services and jobs

| Command | Where in VYRON | M | Built |
|---|---|---|---|
| `systemctl list-units`, `--failed` | Services: running / failed / all | 10 | yes |
| `systemctl start, stop, restart, reload, enable, disable, status` | Services: row actions | 10 | yes |
| `systemctl is-active`, `is-enabled` | Services: status columns | 10 | yes |
| `systemctl cat` | Services: Show unit file | 10 | yes |
| `systemctl daemon-reload`, `reset-failed` | Services: actions menu | 10 | yes |
| `systemctl edit` | Terminal only for v1 (roadmap); the unit file can be edited in the editor with sudo | - | |
| `journalctl -u`, `-f`, `-p err`, `-b` | Services: live journal; Logs: journal viewer with level filter | 10 | yes |
| `journalctl --disk-usage`, `--vacuum-size` | More → Disks: Make room | 12 | yes |
| `service` | Same Services panel on systems without systemd | 10 | yes |
| `rc-status`, `rc-service`, `rc-update` (Alpine) | Services: OpenRC mode | 10 | yes |
| `pm2 list, restart, reload, stop, delete, logs, save` | Services → PM2 | 10 | yes |
| `supervisorctl status, start, stop, restart, reread, update` | Services → Supervisor | 10 | yes |
| `crontab -l`, `crontab -e`, `crontab -l -u root` | More → Cron: view and edit (schedule in words, syntax check, disable, run now, next runs) | 11 | yes |
| `systemctl list-timers` | More → Cron → Timers | 10 | yes |
| `at`, `atq`, `atrm` | Terminal only: rarely installed | - | |
| `systemd-analyze blame` | Terminal only: boot-time tuning is rare on servers | - | |
| `logrotate -d`, `-f` | Terminal only for v1 (roadmap) | - | |

## Containers

| Command | Where in VYRON | M | Built |
|---|---|---|---|
| `docker ps -a`, `docker stats` | Docker → Containers (state, health, ports, CPU, memory) | 8 | yes |
| `docker start, stop, restart, pause, unpause, kill, rm, rename` | Docker → Containers: row and bulk actions | 8 | yes |
| `docker logs -f --tail --since --until --timestamps` | Docker → container → Logs | 8 | yes |
| `docker exec -it … sh` | Docker → container → Shell (terminal tab) | 8 | yes |
| `docker inspect` | Docker → container → Inspect | 8 | yes |
| `docker top` | Docker → container → Processes | 8 | yes |
| `docker cp` | Docker → container → Copy files in / out | 8 | yes |
| `docker events` | Docker → Events | 8 | yes |
| `docker update` | Docker → container → Restart policy and limits | 8 | yes |
| `docker images`, `pull`, `rmi`, `image prune` | Docker → Images | 8 | yes |
| `docker volume ls, inspect, create, rm, prune` | Docker → Volumes | 8 | yes |
| `docker network ls, inspect, create, rm, connect, disconnect` | Docker → Networks | 8 | yes |
| `docker system df`, `system prune`, `builder prune` | Docker → Disk usage (guarded prune) | 8 | yes |
| `docker compose ls, ps, up, down, restart, pull, build, logs` | Docker → Stacks | 8 | yes |
| `docker compose config` | Docker → Stacks → Validate (also before saving a compose file) | 8 | yes |
| `docker compose up -d SVC`, `restart SVC`, `up --no-deps -d SVC` | Docker → Stacks → service actions | 8 | yes |
| `docker port` + tunnel | Docker → container → Open in browser | 9 | yes |
| `docker login`, `tag`, `push`, `save`, `load`, `history` | Terminal only for v1 (roadmap) | - | |

## Git

| Command | Where in VYRON | M | Built |
|---|---|---|---|
| `git status`, `git diff` | Git bar; Git → Status (changed files with diff) | 5 | yes |
| `git fetch --prune` | Git bar: Fetch (account popup) | 5 | yes |
| `git pull` (`--ff-only`, `--rebase`, `--autostash`) | Git bar: Pull (account popup) | 5 | yes |
| `git log HEAD..@{u}`, `git diff --stat HEAD..@{u}` | Git: Incoming changes preview | 5 | yes |
| `git switch`, `git checkout`, `git branch`, `git branch -d` | Git: Switch branch (searchable), create, delete | 5 | yes |
| `git stash`, `git stash pop`, `git restore` | Git → Status: stash, pop, discard | 5 | yes |
| `git log`, `git log -- <file>`, `git blame` | Git → Log; file history and blame from the file's menu | 5 | yes |
| `git tag`, `git checkout <tag>`, `git describe` | Git → Tags; deployed-version label | 5 | yes |
| `git reset --hard origin/<branch>` | Git → more → Reset to remote (typed confirmation) | 5 | yes |
| `git reflog`, `git reset --hard HEAD@{1}` | Git → more → Reflog; Undo last pull | 5 | yes |
| `git revert` | Git → Log → Revert commit | 5 | yes |
| `git clean -nd`, `git clean -fd` | Git → Status → Clean untracked (preview first) | 5 | yes |
| `git clone` | Files: Clone a repository here (account popup) | 5 | yes |
| `git submodule update --init --recursive` | Git → more → Update submodules | 5 | yes |
| `git remote get-url`, `set-url` | Git → more → Remote URL | 5 | yes |
| `git commit`, `git push` | Git → more → Commit, Push | 5 | yes |
| `git config --global --add safe.directory` | Offered as a one-click fix for the "dubious ownership" error | 5 | yes |
| `git cherry-pick`, `git worktree`, `git bisect`, `git rebase -i` | Terminal only: development work, rare on servers that only pull | - | |

## Web server and certificates

| Command | Where in VYRON | M | Built |
|---|---|---|---|
| `nginx -t`, `nginx -s reload` | More → Web server: Test and reload (never reloads on a failed test) | 11 | yes |
| `nginx -T`, `nginx -V` | More → Web server: Show full config, build info | 11 | yes |
| `apachectl configtest`, `apachectl -k graceful`, `httpd -S` | More → Web server (Apache): Test and reload, list sites | 11 | yes |
| `caddy validate`, `caddy reload` | More → Web server (Caddy): Test and reload | 11 | yes |
| `php-fpm -t`, reload PHP-FPM | More → Web server → PHP-FPM: Test and reload; Laravel preset | 6, 11 | yes |
| `certbot certificates`, `certbot renew --dry-run` | More → Certificates | 11 | yes |
| `openssl x509 -enddate`, `-checkend` | More → Certificates: expiry and warning | 11 | yes |
| `openssl s_client -connect` | More → Certificates: "Check what the site serves" | 11 | yes |
| access-log summary (`awk`, `sort`, `uniq -c`) | Logs: Count visits | 12 | yes |

## Databases

| Command | Where in VYRON | M | Built |
|---|---|---|---|
| `mysql`, `psql` (browse and query) | Database → Open database (Adminer through a tunnel) | 9 | yes |
| `mysqldump`, `pg_dump`, restore | Database → Backup, Restore | 9 | yes |
| `mysqladmin ping`, `pg_isready` | Database: status | 9 | yes |
| database sizes, connection count | Database: Quick info | 9 | yes |
| `redis-cli ping`, `INFO`, `DBSIZE` | Database → Redis: Quick info (read-only) | 12 | yes |
| `mongosh --eval` status | Database → MongoDB: Quick info (read-only) | 12 | yes |
| any other client | Database → Tunnel (3306, 5432, 27017, 6379) for your own desktop client | 9 | yes |

## Security

| Command | Where in VYRON | M | Built |
|---|---|---|---|
| `ufw status`, `ufw allow`, `deny`, `delete` | More → Firewall | 11 | yes |
| `firewall-cmd --list-all`, `--add-port`, `--remove-port` | More → Firewall (firewalld) | 11 | yes |
| `fail2ban-client status`, `set <jail> unbanip` | More → Security → fail2ban | 12 | yes |
| listening-port audit | More → Security: Check-up | 12 | yes |
| permissions of secret files | More → Security: Check-up | 12 | yes |
| SELinux / AppArmor state | More → Security: Check-up | 12 | yes |

## System

| Command | Where in VYRON | M | Built |
|---|---|---|---|
| `uname`, `lsb_release`, `/etc/os-release`, `hostnamectl` | Overview: Server facts | 7 | yes |
| `hostnamectl set-hostname` | More → System: Hostname (confirmed) | 12 | yes |
| `timedatectl`, `date` | More → System: Time and timezone; clock drift | 12 | yes |
| `chronyc tracking`, `timedatectl timesync-status` | More → System: Time sync status | 12 | yes |
| `env`, `printenv` | Projects: Edit .env. The shell environment itself: Terminal | 6 | yes |
| `dmesg` | Logs: Kernel log | 10 | yes |
| `sysctl` | Terminal only: kernel tuning is rare and easy to get wrong | - | |
| `reboot`, `shutdown` | More → Power (typed confirmation) | 11 | yes |

## Runtimes

| Command | Where in VYRON | M | Built |
|---|---|---|---|
| `node -v`, `npm -v`, `nvm ls` | More → System: Installed tools (checked through the login shell) | 12 | yes |
| `php -v`, `composer -V` | More → System: Installed tools | 12 | yes |
| `python3 --version`, `pip --version` | More → System: Installed tools | 12 | yes |
| `java -version`, `go version`, `ruby -v` | More → System: Installed tools | 12 | yes |
| `docker --version`, database client versions | More → System: Installed tools | 12 | yes |

## Per-stack commands

The commands each stack needs at deploy, restart, log and debug time are listed in `docs/STACKS.md`,
together with the buttons VYRON proposes when it detects that stack.

## Terminal-only summary

Everything marked "Terminal only" above, in one place, with the reason:

| Commands | Reason |
|---|---|
| `locate` | Needs an index on the server |
| `lsattr`, `chattr` | Rare; easy to make files unmanageable |
| `pidstat`, `iotop`, `sar`, `strace`, `tcpdump` | Need extra packages and root; only useful live |
| `umount`, `fallocate` + `mkswap`, `sysctl` | Persistent or disruptive system changes |
| `useradd`, `usermod`, `userdel`, `passwd`, `faillock` | A mistake locks people out |
| `apt install / remove / search`, `snap`, `apt-mark hold` | Deliberate acts with prompts; VYRON opens a terminal for them |
| `systemctl edit`, `systemd-analyze`, `logrotate`, `at` | Rare; on the roadmap where useful |
| `docker login / tag / push / save / load / history` | Registry work; on the roadmap |
| `git cherry-pick / worktree / bisect / rebase -i` | Development work |
| free-form `awk`, `sort`, `uniq`, `watch`, `nohup` | General-purpose tools with no single button meaning |
