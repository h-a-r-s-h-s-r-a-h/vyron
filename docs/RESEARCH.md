# Research and gap analysis

**Purpose:** find every useful command and feature that the v1 feature list lacks, decide what goes into v1,
and record where each idea was seen. This is milestone R. Nothing here is copied from another product:
ideas only, re-designed for VYRON.

- **Date of the main pass:** 29 December 2026.
- **Method:** web search and reading of official documentation, release notes of roughly the last 12 months, and the
  most-voted open requests on each tool's public tracker. A feature is attributed to a tool only when it was seen on
  a page that was actually read; that page is linked.
- **Not hands-on:** the tools were studied through their documentation, not installed and used.
- **How to add to this file:** each milestone starts with a short gap check of its own area. Append the new rows to the
  matching table and note the date in section 9.

## How to read the tables

| Column | Meaning |
|---|---|
| Effort | S = hours, M = a day or two, L = more |
| Decision | **Add in v1**, **Roadmap** (good, not now), **Reject** (does not fit), or **In brief** (the v1 list already has it) |
| Milestone | Where an "Add in v1" row is built (see `docs/PROGRESS.md`) |

A row is added to v1 only when all of this holds: it is useful weekly or in an emergency to someone running web apps
on Linux servers; it works over plain SSH with nothing installed on the server, from all three desktop systems, and
hides itself when the server lacks the tool; it obeys the security rules (one quoting function, no secrets on the
server, confirmations for destructive actions); it stays inside the performance budgets; it is not on the
out-of-scope list; and an acceptance check can be written for it and passed.

A row marked "Add in v1" that turns out not to pass its acceptance check is moved to the roadmap with the reason,
here and in the README.

## 1. Tools studied

| Group | Tools |
|---|---|
| Desktop SSH clients and managers | Termix, XPipe, electerm, Tabby, Termius, MobaXterm, WinSCP, ServerBox, and newer Rust or Tauri based managers found during the search: Arcnix, Pylon, FileTerm, SSH Desktop |
| Server panels and monitors | Cockpit, Webmin, 1Panel, Netdata, btop, Glances |
| Container and deployment tools | Portainer (community edition), Dockge, lazydocker, lazygit, Coolify, Dokploy, CapRover |

Notes on what could not be studied properly are in section 8.

## 2. Connections, vault, terminal, files

| Candidate | Seen in | Who needs it | Effort | Risk | Decision | Milestone | Reason |
|---|---|---|---|---|---|---|---|
| Reusable identities (one saved login used by many servers) | XPipe <https://github.com/xpipe-io/xpipe>; Termius <https://docs.termius.com/organize-and-connect-to-hosts/connecting-to-a-server.md> | Anyone rotating a key across many servers | M | Changes the vault model, so it must be decided before servers are built | Add in v1 | 2 | One edit instead of thirty; cheap now, costly to retrofit |
| Read-only lock per server, enforced in the core | Termix <https://docs.termix.site/plugins/service-manager> | Production servers | S | A lock only in the UI would be false safety | Add in v1 | 2 | Strengthens the production flag |
| Redacted connection diagnostics that can be copied | ServerBox <https://github.com/lollipopkit/flutter_server_box/releases> | "Why will this server not connect?" | S | Redaction must be the default | Add in v1 | 2 | Speeds up troubleshooting |
| Notes per server and per project | Termix <https://docs.termix.site/plugins/notes>; XPipe <https://docs.xpipe.io/guide/hub> | Runbooks during an emergency | S | Secrets typed into notes: notes live in the vault | Add in v1 | 2 | Knowledge stays with the server |
| Import preview that marks duplicates | Arcnix <https://github.com/arcnix-org/arcnix/blob/main/CHANGELOG.md> | First-time import of `~/.ssh/config` | S | None | Add in v1 | 2 | Avoids double entries |
| Start-up command per server (for example attach to tmux when present) | Termius <https://docs.termius.com/terminal/snippets.md>; Termix <https://docs.termix.site/plugins/ssh-terminal> | Long-running work that must survive a dropped link | S | The command is the user's; VYRON never installs tmux | Add in v1 | 4 | Covers session persistence without a server-side agent |
| Multi-line paste shown in an editable preview before it runs | Tabby <https://github.com/Eugeny/tabby>; electerm <https://github.com/electerm/electerm/releases> | Daily, most of all on production | S | None | Add in v1 | 4 | The brief already warns; editing the paste is the useful part |
| Bell and "unseen output" marker on background terminal tabs, optional notification | electerm <https://github.com/electerm/electerm/wiki/Terminal-bell-and-notifications> | Waiting for builds | S | A notification can show output: host name can be hidden | Add in v1 | 4 | Cheap and used daily |
| "cd terminal here" from the file panel | MobaXterm <https://mobaxterm.mobatek.net/documentation.html>; Termix <https://docs.termix.site/plugins/file-manager> | Daily | S | None | Add in v1 | 4 | Ends re-navigation |
| File panel follows the terminal's folder | same | Daily | M | Folder detection is unreliable on unusual shells | Roadmap | - | Needs shell integration |
| Terminal watchers (alert on a pattern or on silence) | Termix <https://docs.termix.site/plugins/ssh-terminal> | Waiting for builds | M | Notifications leak output | Roadmap | - | The bell marker covers the common case |
| Detached long tasks that outlive the app, with re-attach | Arcnix (changelog 0.2.0, same URL) | Migrations, long builds | M | Leftover units on the server; needs a fallback without systemd | Roadmap | - | Valuable, but adds server-side state that must be cleaned up reliably |
| Overwrite prompt shows size and time of both files | WinSCP <https://winscp.net/eng/docs/ui_overwrite> | Every upload conflict | S | None | Add in v1 | 3 | Makes the choice informed |
| Optional checksum verification after a transfer | WinSCP <https://winscp.net/eng/docs/resume>; Pylon <https://github.com/TheHolyOneZ/Pylon> | Large or important uploads | S | Extra server CPU for big files | Add in v1 | 3 | Proves the file arrived intact |
| Exclude patterns for folder transfers (`node_modules`, `.git`) | WinSCP <https://winscp.net/eng/docs/file_mask> | Uploading project folders | S | Silent skips: show the count | Add in v1 | 3 | Saves minutes per upload |
| Trash restore refuses to overwrite what now sits at that path | Termix <https://docs.termix.site/plugins/file-manager> | Restoring a deleted file | S | None | Add in v1 | 3 | Prevents a second data loss |
| Resume a partial transfer | WinSCP <https://winscp.net/eng/docs/resume> | Flaky links | M | Temporary file loses owner and attributes | Roadmap | - | Cancel-safe transfers come first |
| Open a remote file in the user's own editor and upload on save | XPipe <https://docs.xpipe.io/guide/file-browser> | People attached to their editor | M | Secrets in local temporary files | Roadmap | - | The built-in editor covers v1 |
| Two-way folder synchronisation with preview; watch-and-upload | WinSCP <https://winscp.net/eng/docs/task_synchronize_full> | Static sites | M | Deletions, timestamps | Roadmap | - | Powerful but risky |
| Transfer speed limit | electerm request <https://github.com/electerm/electerm/issues/3485> | Shared links | S | None | Roadmap | - | Not weekly |
| Saved workspaces (tabs, splits, servers) | electerm <https://github.com/electerm/electerm/releases> | Daily start-up | M | None | Roadmap | - | Pleasant, not urgent |
| Session output logs | Termius <https://docs.termius.com/organize-and-connect-to-hosts/session-logs.md> | Review after an incident | M | Secrets on disk | Roadmap | - | Needs an encryption design |
| Shell-history panel, recorded macros | Arcnix (changelog 0.6.0); electerm <https://github.com/electerm/electerm/wiki/quick-commands> | Repeated tasks | M | Captures passwords | Roadmap | - | Snippets and pipelines cover most of it |
| Import from PuTTY, MobaXterm, CSV | Termius <https://docs.termius.com/getting-started/import-existing-hosts.md> | Onboarding | M | Foreign formats | Roadmap | - | One-time value |
| Mosh, Zmodem, X11 forwarding | Tabby <https://github.com/Eugeny/tabby> | Niche | L | Server install, UDP, local X server | Reject | - | Needs software on the server or the desktop |

## 3. Git and deploy

| Candidate | Seen in | Who needs it | Effort | Risk | Decision | Milestone | Reason |
|---|---|---|---|---|---|---|---|
| Preview of incoming commits and files before a pull; "remote has new commits" badge | lazygit <https://github.com/jesseduffield/lazygit/releases/tag/v0.66.0> | Every deploy | S | None | Add in v1 | 5 | Ends blind pulls |
| Deployed-version label that also works on a detached HEAD (`git describe`) | lazygit <https://github.com/jesseduffield/lazygit/releases/tag/v0.67.0> | Always | S | None | Add in v1 | 5 | A tag checkout otherwise looks broken |
| Compare two refs (deployed commit against a tag or branch) | lazygit <https://github.com/jesseduffield/lazygit> | Before a release | S | None | Add in v1 | 5 | Answers "what is in this release" |
| Reflog view and "undo last pull" | lazygit (same page) | A bad pull | S | Discards local changes: typed confirmation | Add in v1 | 5 | Works even when VYRON has no run history |
| Clean untracked files, with a dry-run preview first | lazygit (same page) | Leftover files block a pull | S | May delete uploads: preview and confirm | Add in v1 | 5 | Completes "discard" |
| Roll back to any earlier successful run, not only the last | Coolify <https://coolify.io/docs/applications/deployments/rollbacks>; CapRover <https://caprover.com/docs/deployments/builds-logs> | Emergency | S | Does not undo migrations: the dialog says so | Add in v1 | 6 | The history already stores every commit |
| Health check with retries, timeout, start-up wait, expected status and expected text | Coolify <https://coolify.io/docs/applications/configuration/health-checks> | Every deploy | S | None | Add in v1 | 6 | Slow starters fail a single-shot check |
| A pipeline step may be marked "may fail" (warn, do not stop) | Coolify <https://coolify.io/docs/applications/configuration/general> | Cache warm-up, optional steps | S | None | Add in v1 | 6 | A fixed stop-on-failure rule does not fit every stack |
| Keep the last N run logs per project, clear older ones | Dokploy <https://docs.dokploy.com/docs/core/deployments-queue> | Housekeeping | S | None | Add in v1 | 6 | Bounds local data |
| Maintenance mode commands in the Laravel preset (`artisan down` / `up`) | Coolify <https://github.com/coollabsio/coolify/releases/tag/v4.5.0> | Migrations | S | None | Add in v1 | 6 | Two more preset buttons |
| Per-step timeout and cancel | Dokploy (same page); Coolify <https://coolify.io/docs/applications/deployments/overview> | Hung builds | - | - | In brief | 6 | Sections 4.3 and 6.10 |
| Mask secrets in the `.env` editor and redact them from output | Coolify <https://coolify.io/docs/applications/configuration/environment-variables> | Screen sharing | - | - | In brief | 3, 6 | Sections 6.5 and 8.1 |
| Variable sets per environment, shared variables | Dokploy <https://docs.dokploy.com/docs/core/variables> | Staging and production | M | Secrets stored locally | Roadmap | - | Needs a storage design |
| Skip steps when the relevant files did not change | Coolify (general page) | Faster deploys | M | A wrongly skipped build | Roadmap | - | Optimisation only |
| Release folders with a "current" link and keep-N releases | not seen in any tool studied | Zero-downtime deploys | L | Changes how projects are laid out | Roadmap | - | Was looked for and not found documented; needs its own design |
| Deploy result sent to a chat service or webhook | Coolify <https://coolify.io/docs/core/notifications/events> | Away from the desk | S | A network call outside the brief | Reject | - | The brief allows no network call it does not describe; system notifications cover it |
| Commit graph, cherry-pick, restore one file from a commit | lazygit <https://github.com/jesseduffield/lazygit/blob/master/docs/keybindings/Keybindings_en.md> | Hot fixes | M | Server diverges from the remote | Roadmap | - | Rare on pull-only servers; the terminal is one click away |
| Bisect, interactive rebase, staging single hunks | lazygit (same page) | Developers | L | - | Reject | - | Development work, not server work |
| Push-triggered or scheduled automatic deploys | Coolify, Dokploy, Termix <https://docs.termix.site/plugins/git> | Unattended operations | L | Needs an always-running host | Reject | - | Conflicts with a local-first desktop app |

## 4. Metrics, processes, alerts

| Candidate | Seen in | Agentless source | Effort | Risk | Decision | Milestone | Reason |
|---|---|---|---|---|---|---|---|
| CPU time split: iowait, steal, irq, blocked tasks | Glances <https://glances.readthedocs.io/en/latest/aoa/cpu.html> | `/proc/stat` (already read) | S | None | Add in v1 | 7 | Explains "slow but the CPU looks idle" on a VPS |
| Pressure (stall) for CPU, memory and I/O | Netdata <https://github.com/netdata/netdata/tree/master/src/collectors/proc.plugin> | `/proc/pressure/{cpu,memory,io}`; hidden when absent | S | None | Add in v1 | 7 | Best single saturation signal |
| Out-of-memory kills: counter and victims | Netdata <https://raw.githubusercontent.com/netdata/netdata/master/src/health/health.d/ram.conf> | `/proc/vmstat` `oom_kill`; kernel log | S | Kernel log may need sudo | Add in v1 | 7 | The commonest silent crash |
| Hours-until-full forecast for disks and inodes | Netdata <https://raw.githubusercontent.com/netdata/netdata/master/src/health/health.d/disks.conf> | Computed locally from `df` history | S | None | Add in v1 | 7 | No server cost |
| Disk busy time and wait; swap-in and swap-out rate; committed and dirty memory | same; Glances <https://glances.readthedocs.io/en/latest/aoa/memory.html> | `/proc/diskstats`, `/proc/vmstat`, `/proc/meminfo` | S | None | Add in v1 | 7 | Same files, more insight |
| Limit headroom: open files, process ids, connection tracking | Netdata <https://raw.githubusercontent.com/netdata/netdata/master/src/health/health.d/file_descriptors.conf> | `/proc/sys/fs/file-nr`, `/proc/sys/kernel/pid_max`, `/proc/sys/net/netfilter/nf_conntrack_{count,max}` | S | None | Add in v1 | 7 | Tiny reads; outage-class faults |
| Network health: TCP retransmits, listen-queue overflows, per-interface errors and drops | Netdata <https://raw.githubusercontent.com/netdata/netdata/master/src/health/health.d/tcp_listen.conf> | `/proc/net/snmp`, `/proc/net/netstat`, error columns of `/proc/net/dev` | S | None | Add in v1 | 7 | The error columns are already read |
| Zombie and uninterruptible process counts | Glances <https://raw.githubusercontent.com/nicolargo/glances/develop/conf/glances.conf> | Process states from the existing `ps` | S | None | Add in v1 | 7 | Cheap early warning |
| Software RAID state | Netdata <https://raw.githubusercontent.com/netdata/netdata/master/src/health/health.d/mdstat.conf> | `/proc/mdstat`; hidden when absent | S | None | Add in v1 | 7 | A degraded array is a real failure |
| Spike capture also stores the nearby warning log lines | Cockpit <https://cockpit-project.org/blog/cockpit-240.html> | `journalctl --since -2min -p warning -n 50`, else the system log tail | S | None | Add in v1 | 7 | Extends the planned capture |
| Alert rules with warn and critical levels, raise and clear thresholds, minimum duration, mute | Glances <https://glances.readthedocs.io/en/latest/aoa/events.html> | Local | S | None | Add in v1 | 7 | Stops alerts from flapping |
| Kill safety: check the process is still the same one, protect VYRON's own SSH session, signal picker, renice | Termix <https://docs.termix.site/plugins/process-manager>; btop <https://github.com/aristocratos/btop/releases/tag/v1.4.6> | `/proc/<pid>/stat` start time; `kill -<signal>`; `renice` | S | None | Add in v1 | 7 | Avoids killing the wrong process |
| Process detail: working folder, limits, open-file count, owning service, environment variable **names** | Webmin <https://webmin.com/docs/modules/running-processes/>; Termix (same page) | `/proc/<pid>/{cwd,limits,cgroup,environ}`, `ls /proc/<pid>/fd` | S | Environment values are secrets: names only | Add in v1 | 7 | Standard in every monitor |
| Process tree, grouping by program, per-process disk I/O | btop (same page); Glances <https://glances.readthedocs.io/en/latest/aoa/ps.html> | `/proc/<pid>/io` needs root | M | - | Roadmap | - | Table with sort and filter comes first |
| Top services by CPU and memory | Cockpit <https://cockpit-project.org/blog/cockpit-292.html> | control-group files | M | Differs between systemd and OpenRC | Roadmap | - | Needs per-init-system work |
| Temperatures and fans | Glances <https://glances.readthedocs.io/en/latest/aoa/sensors.html> | `/sys/class/hwmon`, `/sys/class/thermal` | S | None | Roadmap | - | Absent on most virtual servers |
| Saved checks per server (URL, port, process, file freshness) | Webmin <https://webmin.com/docs/modules/system-and-server-status/> | `curl`, direct TCP channel | M | Polling load | Roadmap | - | On-demand network tools are in v1 |
| Longer metric history, export, reading `sar` archives | 1Panel <https://1panel.pro/docs/v2/user_manual/system/monitor/> | Local store; `sar -f` | M | None | Roadmap | - | The brief fixes history at 30 minutes |
| Hardware inventory, disk health (SMART), graphics cards | Webmin <https://github.com/webmin/webmin/releases/tag/2.670> | `/sys/class/dmi/id`, `smartctl` | M | Needs root and extra packages | Roadmap | - | A minority of web hosts |
| Per-process network usage | btop request <https://github.com/aristocratos/btop/issues/495> | Needs a kernel probe | L | - | Reject | - | Not possible agentless with standard tools |

## 5. Docker

| Candidate | Seen in | Command | Effort | Risk | Decision | Milestone | Reason |
|---|---|---|---|---|---|---|---|
| One-click stack update: pull, recreate, prune the old image | Dockge <https://github.com/louislam/dockge>; Portainer <https://docs.portainer.io/user/docker/stacks/edit> | `docker compose pull && docker compose up -d --remove-orphans && docker image prune -f` | S | Short restart | Add in v1 | 8 | The commonest compose chore |
| Actions on one service inside a stack | lazydocker <https://github.com/jesseduffield/lazydocker/blob/master/docs/keybindings/Keybindings_en.md>; Dockge request <https://github.com/louislam/dockge/discussions/123> | `docker compose up -d SVC`, `restart SVC`, `stop SVC`, `up -d --force-recreate SVC` | S | None | Add in v1 | 8 | Whole-stack actions are too coarse |
| Rebuild without cache, force recreate, guarded down-with-volumes | lazydocker <https://github.com/jesseduffield/lazydocker/blob/master/docs/Config.md> | `docker compose build --no-cache --pull`, `up -d --force-recreate`, `down --volumes` | S | Volumes hold data: typed confirmation | Add in v1 | 8 | Standard escape hatches |
| Validate a compose file before saving it | Portainer <https://docs.portainer.io/user/docker/stacks/edit>; Dokploy <https://docs.dokploy.com/docs/core/docker-compose> | `docker compose -f F config -q` | S | None | Add in v1 | 8 | Catches bad YAML before it is applied |
| Logs for a time range | Portainer <https://docs.portainer.io/user/docker/containers/logs> | `docker logs --since 2h --until 30m C` | S | None | Add in v1 | 8 | A tail misses the crash window |
| Volumes: used-by, size, create | Portainer <https://docs.portainer.io/user/docker/volumes> | `docker ps -a --filter volume=V`, `docker system df -v`, `docker volume create` | S | None | Add in v1 | 8 | Stops deleting live data |
| Networks: create, remove, inspect, connect, disconnect | Portainer <https://docs.portainer.io/user/docker/networks> | `docker network create`, `rm`, `inspect`, `connect`, `disconnect` | S | Disconnect can break routing: confirm | Add in v1 | 8 | List-only is a dead end |
| Prune unused images by age; view and prune the build cache | Portainer <https://github.com/portainer/portainer/releases/tag/2.41.0>; Dokploy <https://docs.dokploy.com/docs/core/docker-dashboard> | `docker image prune -a --filter until=168h`, `docker buildx du`, `docker builder prune -f` | S | Removes rollback images: confirm | Add in v1 | 8 | Finer than a system prune |
| Restart policy and CPU/memory limits: show and change on a live container | Portainer <https://docs.portainer.io/user/docker/containers/advanced> | `docker update --restart unless-stopped --memory 512m --cpus 1 C` | S | Lost when compose recreates the container: say so | Add in v1 | 8 | An emergency fix without a redeploy |
| Stack status that treats a one-shot container exiting 0 as fine | Dockge issue <https://github.com/louislam/dockge/issues/806> | `docker compose ps -a --format json` | S | None | Add in v1 | 8 | Avoids false alarms |
| Alerts on the overview: unhealthy, restart loop, killed for memory | Netdata <https://raw.githubusercontent.com/netdata/netdata/master/src/health/health.d/docker.conf> | `docker ps -a --format`, `docker inspect` every 30 s | S | None | Add in v1 | 8 | Containers are where web apps live |
| Memory shown in MB/GB next to percent | lazydocker request <https://github.com/jesseduffield/lazydocker/issues/665> | - | S | None | Add in v1 | 8 | Design rule for every memory figure |
| "Update available" check for an image | Dockge request (210 votes) <https://github.com/louislam/dockge/discussions/239> | compare local and registry digests | M | Registry rate limits and logins | Roadmap | - | Popular, but needs registry credentials handled safely first |
| Private registry login that leaves nothing behind | CapRover <https://caprover.com/docs/deployments> | temporary `--config` folder, `--password-stdin` | M | Token briefly on the server | Roadmap | - | Same model as the git one-shot credential; after v1 |
| Volume backup and restore to an archive | Dokploy <https://docs.dokploy.com/docs/core/volume-backups> | helper container with `tar` | M | Inconsistent while the app writes | Roadmap | - | Needs a stop-first workflow |
| Browse files in a volume or container | Portainer <https://docs.portainer.io/user/docker/volumes/browse> | `docker exec C ls`, helper container | M | Minimal images lack `ls` | Roadmap | - | After copy in and out |
| Compose profiles and scale | lazydocker request <https://github.com/jesseduffield/lazydocker/issues/423> | `--profile P`, `--scale SVC=3` | S | Port clashes | Roadmap | - | Niche |
| Image layers, save and load between servers | lazydocker <https://github.com/jesseduffield/lazydocker> | `docker history`, `docker save`, `docker load` | S | Large files | Roadmap | - | Occasional |
| Scheduled commands inside a container | Coolify <https://coolify.io/docs/applications/operations/scheduled-tasks> | a crontab line with `docker exec` | M | Log growth | Roadmap | - | Extends the cron screen later |
| Duplicate or edit a container, commit a container to an image | Portainer <https://docs.portainer.io/user/docker/containers/edit> | - | L | Fragile | Reject | - | Compose covers the real need |

## 6. Services, web server, cron, firewall, security, system

| Candidate | Seen in | Command or source | Effort | Risk | Decision | Milestone | Reason |
|---|---|---|---|---|---|---|---|
| Restore the previous config automatically when the test fails after an edit | Termix <https://docs.termix.site/plugins/web-servers> | `nginx -t`, `apachectl configtest`, `caddy validate`; local version history | S | None | Add in v1 | 11 | Makes every config edit reversible |
| Access-log summary on demand: status mix, share of 5xx, top addresses and paths | Termix (same page); Netdata <https://raw.githubusercontent.com/netdata/netdata/master/src/health/health.d/web_log.conf> | `tail -n 20000 access.log` through `awk`, `sort`, `uniq -c` | M | Custom log formats: detect the common one, else say so | Add in v1 | 12 | Answers "who is hammering us" |
| Certificate expiry surfaced on the fleet overview | Netdata <https://raw.githubusercontent.com/netdata/netdata/master/src/health/health.d/x509check.conf>; Termix <https://docs.termix.site/plugins/certificates> | `openssl x509 -enddate -noout -in <cert>` daily | S | None | Add in v1 | 11 | The planned list has no alert |
| Cron: disable a job without deleting it, run it now with output, next run times | Termix <https://docs.termix.site/plugins/cron>; 1Panel <https://1panel.pro/docs/v2/user_manual/cronjobs/> | comment the line; run the command; local schedule arithmetic | S | "Run now" has a different environment from cron: say so | Add in v1 | 11 | Small, used often |
| Firewall: refuse to enable it while the current SSH port is not allowed, offer to allow it first | Termix <https://docs.termix.site/plugins/firewall> | `ufw status`, `ufw allow <port>/tcp` | S | None | Add in v1 | 11 | Prevents the classic lock-out |
| Firewall changes that roll back by themselves unless confirmed | Termix (same page) | a timer on the server | M | The timer must run without the connection | Roadmap | - | Strong idea; needs reliable server-side clean-up |
| fail2ban: jails, banned addresses, unban; refuses to ban your own address | Termix (same page); 1Panel <https://1panel.pro/docs/v2/user_manual/toolbox/fail2ban> | `fail2ban-client status [jail]`, `set <jail> unbanip <ip>` | S | Needs sudo | Add in v1 | 12 | A frequent emergency: a customer is locked out |
| Pending updates listed with security updates first; automatic-update status | Termix <https://docs.termix.site/plugins/package-manager>; Cockpit <https://github.com/cockpit-project/cockpit/releases/tag/371> | `apt list --upgradable`, `dnf updateinfo list --security`, `/etc/apt/apt.conf.d/20auto-upgrades`, `systemctl is-enabled dnf-automatic.timer` | S | Differs per distribution | Add in v1 | 11 | Makes the list actionable |
| Reclaim-space assistant: sizes first, then confirm each clean-up | 1Panel <https://1panel.pro/docs/v2/user_manual/toolbox/clean/>; lazydocker request <https://github.com/jesseduffield/lazydocker/issues/403> | `docker system df`, `journalctl --disk-usage` / `--vacuum-size`, package cache clean, container log size and truncate | M | Destructive: each item confirmed separately | Add in v1 | 12 | Disk full is the most common emergency |
| Clock drift and time-sync state | Netdata <https://raw.githubusercontent.com/netdata/netdata/master/src/health/health.d/timex.conf> | `date -u +%s` against the laptop clock; `timedatectl show -p NTPSynchronized`; `chronyc tracking` | S | None | Add in v1 | 12 | Explains failing logins and tokens |
| Mandatory access control state and recent denials in the security check-up | Cockpit <https://cockpit-project.org/applications> | `/sys/fs/selinux/enforce`, `/sys/module/apparmor/parameters/enabled`, kernel log | S | None | Add in v1 | 12 | The classic "permission denied after deploy" trap |
| Active login sessions with disconnect | 1Panel <https://1panel.pro/docs/v2/user_manual/system/ssh/> | `who`, `loginctl list-sessions`, `loginctl terminate-session` | S | Must not end VYRON's own session | Add in v1 | 12 | A security emergency |
| Show a unit's file and drop-ins | Termix <https://docs.termix.site/plugins/service-manager> | `systemctl cat <unit>` | S | None | Add in v1 | 10 | Needed to debug a service |
| Edit a unit through override drop-ins, with verify and backup | Termix (same page) | `systemctl edit`, `systemd-analyze verify` | M | A bad unit stops a service | Roadmap | - | The file editor with sudo covers the need for now |
| Swap file: create or resize, swappiness | 1Panel <https://1panel.pro/docs/v2/user_manual/toolbox/quick_settings/> | `fallocate`, `mkswap`, `swapon`, `/etc/fstab` | S | Edits `/etc/fstab`; unsuitable on some file systems | Roadmap | - | A persistent system change that deserves its own careful design |
| Guided editors for log rotation, PHP settings, SSH daemon settings | Webmin <https://webmin.com/docs/modules/ssh-server/> | files plus `logrotate -d`, `php-fpm -t`, `sshd -t` | M | Lock-out | Roadmap | - | The file editor covers the basics |
| Application health: database connections against the maximum, slow queries, web server status pages | Netdata <https://raw.githubusercontent.com/netdata/netdata/master/src/health/health.d/mysql.conf> | `mysqladmin extended-status`, `pg_stat_activity` | M | Credentials and per-app set-up | Roadmap | - | Needs per-app configuration |
| Scheduled database or folder backups with retention | Dokploy <https://docs.dokploy.com/docs/core/databases/backups>; 1Panel (cron page) | the server's own cron | M | Silent failure | Roadmap | - | On-demand backup and restore are in v1 |
| Package vulnerability scan, guided key rotation | Termix <https://docs.termix.site/plugins/security-center> | - | M | Package list leaves the machine; lock-out | Roadmap | - | Opt-in only, later |
| Storage and network configuration (partitions, volume groups, addresses, bonds) | Cockpit <https://cockpit-project.org/applications> | `lsblk`, `lvs`, `nmcli` | L | Lock-out and data loss | Reject | - | High risk, low weekly value; read-only views are in v1 |

## 7. Snippets, tunnels, fleet

| Candidate | Seen in | Effort | Risk | Decision | Milestone | Reason |
|---|---|---|---|---|---|---|
| "Open in browser": tunnel a loopback-only web page or a container's published port to a free local port | XPipe <https://docs.xpipe.io/guide/services>; lazydocker (keybindings page) | S | Local listener on 127.0.0.1 only | Add in v1 | 9 | Builds directly on tunnels |
| Tunnels reconnect by themselves, and do not retry after an authentication failure | Termix <https://docs.termix.site/plugins/tunnels>; Arcnix (changelog 0.5.0) | S | None | Add in v1 | 9 | Removes daily friction |
| Per-server variables usable in snippets | Termius <https://docs.termius.com/terminal/environment-variables.md> | S | Substituted on the laptop, quoted like every other value | Add in v1 | 11 | One snippet fits every server |
| Run a snippet on the selected files (paths passed in) | WinSCP <https://winscp.net/eng/docs/custom_command> | S | Odd file names: the one quoting function | Add in v1 | 11 | Reuses the snippet engine |
| Copy the fully expanded command instead of running it | WinSCP (same page) | S | None | Add in v1 | 11 | Lets the user check before running |
| Fleet "needs attention" list: expiring certificates, failed units, security updates, reboot required | Termix <https://docs.termix.site/plugins/certificates> | S | Polling load: slow tier only | Add in v1 | 7, 11 | Extends the alerts the brief already puts on server cards |
| Broadcast typing pauses at password prompts | Termix <https://docs.termix.site/plugins/ssh-terminal> | M | Prompt detection is a guess | Roadmap | - | Broadcast is clearly marked; pausing needs reliable detection |

## 8. Checks on the candidates the brief already expects

The brief lists candidates it expects to qualify. Each was looked for in real tools. All of them are
**Add in v1** (milestone 12 unless a feature milestone is named).

| Expected candidate | Seen in | Milestone |
|---|---|---|
| Network tools run from the server (ping, traceroute, DNS, port check, HTTP check) | Port check, DNS, traceroute: 1Panel <https://github.com/1Panel-dev/1Panel/releases/tag/v2.6.2>; URL and TCP checks: Termix <https://docs.termix.site/plugins/host-metrics> | 12 |
| Disk analyser; mounts and block devices; swap view | Folder sizes: Glances <https://glances.readthedocs.io/en/latest/aoa/folders.html>; storage: Cockpit <https://cockpit-project.org/applications>; swap: Glances (memory page) | 12 |
| Users and groups, `authorized_keys`, recent and failed logins | Termix <https://docs.termix.site/plugins/user-manager>; Webmin <https://github.com/webmin/webmin/releases/tag/2.650>; Cockpit <https://cockpit-project.org/blog/cockpit-254.html> | 12 |
| systemd timers | Cockpit <https://github.com/cockpit-project/cockpit/releases/tag/356>; Termix (service manager page) | 10 |
| Supervisor | 1Panel <https://1panel.pro/docs/v2/user_manual/toolbox/supervisor/>; Termix (process manager page) | 10 |
| Caddy | Termix <https://docs.termix.site/plugins/web-servers>; Arcnix (changelog 0.4.1) | 11 |
| Runtime versions panel | Partly: 1Panel shows and switches PHP versions <https://1panel.pro/docs/v2/user_manual/websites/website_config_basic/>. A panel across runtimes was not seen | 12 |
| Security check-up | Termix <https://docs.termix.site/plugins/security-center> | 12 |
| `.env` compared with `.env.example` | **Not seen in any tool studied.** Kept: it is small and specific to the env workflow | 6 |
| Find and replace across files with preview | **Not seen in any tool studied.** Kept: the brief asks for it | 12 |
| Compare two files | WinSCP <https://winscp.net/eng/docs/history>; Arcnix (changelog 0.2.0) | 12 |
| Fetch a URL to the server; checksums | Checksums: WinSCP <https://winscp.net/eng/docs/ui_properties>, Pylon. Fetching a URL was not seen | 3, 12 |
| Server-to-server copy and `rsync` sync | Arcnix (changelog 0.4.0); Termix <https://docs.termix.site/plugins/file-manager>; Termius <https://docs.termius.com/organize-and-connect-to-hosts/managing-files-with-sftp.md> | 12 |
| Docker: copy in and out, events, processes in a container, compose validation | Dokploy <https://docs.dokploy.com/docs/core/docker-dashboard>; Portainer <https://docs.portainer.io/user/docker/events>, <https://docs.portainer.io/user/docker/containers/stats>; lazydocker (Config page) | 8 |
| Git: file history and blame, revert, deploy a tag or commit | lazygit <https://github.com/jesseduffield/lazygit/releases/tag/v0.68.0>; Dokploy <https://github.com/Dokploy/dokploy/releases/tag/v0.32.1> | 5, 6 |
| Search rotated and compressed logs | Termix <https://docs.termix.site/plugins/log-search> | 10 |
| Timezone and hostname | 1Panel <https://1panel.pro/docs/v2/user_manual/toolbox/quick_settings/> | 12 |
| Read-only Redis and MongoDB info | Termix <https://docs.termix.site/plugins/databases>; Netdata collectors <https://github.com/netdata/netdata/tree/master/src/go/plugin/go.d/collector> | 12 |

## 9. What users of other tools still ask for

These come from open requests, with their vote counts where the tracker shows them. They shaped the decisions above.

- An "update available" marker for images, Dockge (210): <https://github.com/louislam/dockge/discussions/239>
- Zero-downtime deployment, Coolify (166): <https://github.com/coollabsio/coolify/discussions/3767>
- Volume, network and image management, Dockge (124): <https://github.com/louislam/dockge/discussions/92>
- Control of single containers inside a stack, Dockge (79): <https://github.com/louislam/dockge/discussions/123>
- Per-process network usage, btop (70): <https://github.com/aristocratos/btop/issues/495>
- Dragging a tab out into its own window, Tabby (54): <https://github.com/Eugeny/tabby/issues/581>
- Removing the old image after an update, Dockge (46): <https://github.com/louislam/dockge/discussions/225>
- Viewing long command lines, btop (41): <https://github.com/aristocratos/btop/issues/414>
- Keyword highlighting in the terminal, Tabby (31): <https://github.com/Eugeny/tabby/issues/632>
- Saving a compose file without redeploying, Portainer (30): <https://github.com/portainer/portainer/issues/2732>
- Progress and outcome of long actions such as pulls, Portainer (27): <https://github.com/orgs/portainer/discussions/9344>
- Selecting and copying text in logs, lazydocker (25): <https://github.com/jesseduffield/lazydocker/issues/167>
- Memory in MB/GB instead of percent, lazydocker (24): <https://github.com/jesseduffield/lazydocker/issues/665>
- Grouping processes by name, btop (21): <https://github.com/aristocratos/btop/issues/979>
- CPU, memory and storage monitoring inside a connection manager, XPipe: <https://github.com/xpipe-io/xpipe/issues/370>
- A switch to disable delete, after an accidental folder loss, electerm: <https://github.com/electerm/electerm/issues/2833>
- Cancelling a running task, 1Panel: <https://github.com/1Panel-dev/1Panel/issues/10721>
- Muting a single monitor without deleting it, Webmin: <https://github.com/webmin/webmin/issues/2677>
- `rsync`, a persistent transfer queue, checksum comparison after transfer, WinSCP: <https://winscp.net/tracker/?order=bugs.votes>

What this says about VYRON's own v1 list: trash by default, cancel on every long action, progress for pulls,
copyable log text and server metrics inside the connection manager are all things people ask other tools for,
and all are already in the brief.

## 10. Default alert thresholds

Taken as starting values from the health rules of Netdata (URLs in section 4) and adjusted to the brief where the
brief gives a number. Every threshold is editable per server.

| Alert | Warn | Critical | Clears |
|---|---|---|---|
| Disk space used | 90% (brief) | 95% | below 85% |
| Disk full forecast | under 8 hours | under 2 hours | above 48 hours |
| Inodes used | 90% | 98% | below 80% |
| CPU or memory high | 90% for three samples (brief) | - | below 80% |
| Available memory | under 10% | under 5% | above 15% |
| Out-of-memory kill | any in 30 minutes | - | none for 30 minutes |
| CPU steal | above 10% for 20 minutes | - | - |
| I/O wait | above 40% for 10 minutes | - | - |
| Load average (15 min) | above 2 × cores | above 4 × cores | - |
| Open files, process ids | above 90% of the limit | - | below 80% |
| Listen-queue overflows | more than 1 per minute | more than 5 per minute | - |
| Container | unhealthy, or restarted more than 3 times in 10 minutes | killed for memory | - |
| Certificate expiry | under 14 days (brief) | under 7 days | - |
| Failed units, reboot required | any (brief) | - | - |

A level change is applied only after it has held for two samples, so a value sitting on a threshold does not flap.

## 11. What could not be verified

- **Termius:** its marketing feature page did not load; only its help centre was read. No public request tracker was found for Termius or MobaXterm.
- **MobaXterm:** its "remote monitoring bar" is named in the changelog but not documented.
- **SSH Desktop:** only a self-described listing was found. **DockPilot:** it installs a runner on the server (so it is not agentless) and shows no releases.
- **Webmin:** the module index and the fail2ban page did not load; module names come from its repository and release notes.
- **Cockpit:** the guide index returned nothing; update history and the automatic-update screen are unverified.
- **1Panel:** alert types and thresholds are undocumented.
- **Portainer:** tagging and pushing images, an image layer view, and changing the restart policy on a live container were not confirmed in its documentation (the underlying `docker` commands are standard).
- **Dockge:** no release in the last 12 months (latest 1.5.0).
- **Glances:** its documentation and its sample configuration disagree on default thresholds, so none were taken from it.
- **Not seen anywhere:** release folders with a "current" link, a named deploy lock, scheduled deploys, a general settings editor for kernel parameters.
- Pressure files on older enterprise kernels, and the exact BusyBox flags of each helper, must be tested on the rig (they are, per milestone).
- Vote counts are as shown on 29 December 2026.

## 12. Candidates from the command and stack study

The second part of the research looked at what people type every week and in emergencies (disk full, out of
memory, site down, port in use, certificate expired, cannot log in), and at what each common stack needs.
The full command list is in `docs/COMMAND_COVERAGE.md`, the stacks in `docs/STACKS.md`. Every command found
there that had no button became a row here.

| Candidate | Seen in | Who needs it | Effort | Risk | Decision | Milestone | Reason |
|---|---|---|---|---|---|---|---|
| Deleted files still held open ("df says full, du disagrees") | <https://man7.org/linux/man-pages/man8/lsof.8.html> | Disk-full emergency | S | Restarting the holder is the user's choice | Add in v1 | 12 | Classic hidden-space case; works from `/proc` when `lsof` is missing |
| Empty a log file safely (`truncate -s 0`) | <https://man7.org/linux/man-pages/man1/truncate.1.html> | Runaway log | S | Loses the log: confirm | Add in v1 | 10 | Far safer than deleting a file a process still writes to |
| HTTP check with a timing breakdown (DNS, connect, TLS, first byte) | <https://curl.se/docs/manpage.html> | "Why is the site slow?" | S | None | Add in v1 | 12 | Separates network from backend time |
| Check the certificate a site actually serves; days-left without date arithmetic | <https://docs.openssl.org/master/man1/openssl-s_client/>, <https://docs.openssl.org/master/man1/openssl-x509/> | Certificate emergencies | S | None | Add in v1 | 11 | The certbot list shows what is installed, not what is served |
| Test-then-reload for PHP-FPM; "test SSH config" | <https://raw.githubusercontent.com/php/php-src/master/sapi/fpm/php-fpm.service.in>, <https://man7.org/linux/man-pages/man8/sshd.8.html> | After editing a config | S | None | Add in v1 | 11, 12 | Same safety rule as nginx: never reload on a failed test |
| Show the full merged web server config (`nginx -T`, `httpd -S`) | <https://nginx.org/en/docs/switches.html>, <https://httpd.apache.org/docs/2.4/programs/httpd.html> | Debugging which file wins | S | None | Add in v1 | 11 | Read-only |
| Services panel for OpenRC (Alpine) | <https://docs.alpinelinux.org/user-handbook/0.1a/Working/openrc.html> | Anyone on Alpine | M | A second code path to test | Add in v1 | 10 | The brief requires Alpine to work; without this the Services tab would be empty there |
| Services that need a restart after updates | <https://dnf-plugins-core.readthedocs.io/en/latest/needs_restarting.html> | Weekly patching | S | Tool present only on some systems: hidden otherwise | Add in v1 | 11 | Completes "reboot required" |
| Account status: locked or expired | <https://man7.org/linux/man-pages/man1/chage.1.html> | "Cannot log in" | S | None | Add in v1 | 12 | Read-only |
| "Check fstab" before a reboot | <https://man7.org/linux/man-pages/man8/findmnt.8.html> | Before rebooting a server whose mounts were edited | S | None | Add in v1 | 12 | Read-only; hidden when the tool is missing |
| List detached tmux or screen sessions and attach | <https://man7.org/linux/man-pages/man1/tmux.1.html> | Long-running work | S | None | Add in v1 | 4 | Pairs with the per-server start-up command |
| Database quick info for MySQL and PostgreSQL: alive, version, size per database, connections | <https://dev.mysql.com/doc/refman/8.4/en/mysqladmin.html>, <https://www.postgresql.org/docs/current/monitoring-stats.html> | "Is the database up and how big is it?" | S | Needs the password: same handling as backups | Add in v1 | 9 | Read-only |
| More project presets: WordPress, Rails with Puma, FastAPI, one generic systemd service | `docs/STACKS.md` | Anyone not on the six stacks in the brief | S each | Wrong guesses: every proposal is editable | Add in v1 | 6 | Small, and each is taken from the official deployment page |
| Graceful reload chosen per stack (`pm2 reload`, HUP for Gunicorn, Puma phased restart, `queue:restart`) | `docs/STACKS.md` | Every deploy | S | None | Add in v1 | 6 | A hard restart drops requests |
| Maintenance-mode buttons for Laravel and WordPress | <https://laravel.com/docs/configuration>, <https://developer.wordpress.org/cli/commands/maintenance-mode/> | Migrations | S | None | Add in v1 | 6 | Two preset buttons each |
| Celery preset | <https://docs.celeryq.dev/en/stable/userguide/daemonizing.html> | Python queue workers | S | Layouts vary a lot | Roadmap | - | Works today as custom buttons |
| Pin a package version (`apt-mark hold`) | <https://manpages.debian.org/bookworm/apt/apt-mark.8.en.html> | Avoiding a bad upgrade | S | Forgotten pins block security updates | Roadmap | - | Not weekly |
| Test log rotation (`logrotate -d`) | <https://man7.org/linux/man-pages/man8/logrotate.8.html> | Disk hygiene | S | None | Roadmap | - | Goes with the guided editors |
| Per-process statistics tools, system-call tracing, packet capture | <https://man7.org/linux/man-pages/man1/pidstat.1.html>, <https://man7.org/linux/man-pages/man1/strace.1.html>, <https://man7.org/linux/man-pages/man1/tcpdump.1.html> | Deep debugging | L | Packages and root | Reject | - | Terminal only; listed in the coverage file with the reason |

**A finding that changes the design, not just a row:** Alpine uses OpenRC, not systemd. Every panel that the brief
describes in terms of `systemctl`, `journalctl` or `timedatectl` needs either an OpenRC path or a clear
"not available on this system" state. The capability probe records the init system, and each such panel is tested on the Alpine rig server.

## 13. Gap-check log

| Date | Area | Result |
|---|---|---|
| 2026-12-29 | Main pass, all areas | This document |
| 2026-12-29 | Daily commands and per-stack needs | Section 12, `docs/COMMAND_COVERAGE.md`, `docs/STACKS.md` |

## 14. Count of decisions

Counted by script on 29 December 2026, after the main pass. Recount after every gap check.

| Decision | Rows | Where they go |
|---|---|---|
| Add in v1, found by research | 81 | `docs/FEATURES_ADDED.md`, each with an acceptance check |
| Add in v1, expected by the brief (section 8) | 18 | `docs/FEATURES_ADDED.md` |
| In brief (the v1 list already has it) | 2 | built with the brief's own feature |
| Roadmap | 39 | README roadmap, with the reason |
| Reject | 8 | README roadmap, section "Will not be built", with the reason |

Additions per milestone: M2 5, M3 5, M4 5, M5 6, M6 9, M7 14, M8 13, M9 3, M10 6, M11 13, M12 20.

## Gap checks

### Milestone 1 (29 December 2026)

Compared the brief's section 6.1 with what was built. One gap: the terminal font (not only its size) was missing; added.
No new feature was taken in. No new outside sources were read for this check.

### Milestone 2, 30 December 2026

Compared the plan with section "Servers and connections" above. No new candidate: identities, read-only lock,
diagnostics, notes and import with duplicate marking (A2-01 to A2-05) cover what was found.

### Milestone 3, 30 December 2026

Compared with the file managers listed above. No new candidate. Confirmed: conflict choices, checksums, left-out names and
a trash that never overwrites (A3-01 to A3-05) are what users of other tools miss.

### Milestone 4, 30 December 2026

No new candidate. Joining existing `tmux` and `screen` sessions was already in the command list and is built.

### Milestone 5, 30 December 2026

No new candidate. The six additions A5-01 to A5-06 cover what was found in other git tools for servers.

### Milestone 6, 30 December 2026

Compared with the deploy tools listed above. No new candidate. Zero-downtime releases with a folder per version stay on the
roadmap: they change the layout of the server.

### Milestone 7, 30 December 2026

Compared with the monitors listed above. No new candidate. Not taken over: the history of days, which needs a program on the
server.

### Milestone 8, 30 December 2026

Compared with the Docker tools listed above. No new candidate. Not taken over: editing a container by creating it again, because
a compose file is the better place for that.

### Milestone 9, 30 December 2026

Compared with the tunnel and database tools listed above. No new candidate. Not taken over: an editor for tables in VYRON
itself, because Adminer does that.

### Milestone 10, 30 December 2026

Compared with the service managers and log viewers listed above. No new candidate. Not taken over: writing new units with a form,
because the editor and the drop-in files cover it.

### Milestone 11, 30 December 2026

One search over the news of the server panels of 2026 (<https://webmin.com/uchanges.html>, <https://1panel.pro/blog/>). It named
nothing for cron, firewall or certificates that is missing here. No new candidate.

### Milestone 12, 30 December 2026

One search over the news of server panels of December 2026 (<https://webmin.com/changelog/>, <https://xcloud.host/changelog/>). It
named nothing for disks, users or fail2ban that belongs in this version. Not taken over: checking whether fail2ban watches the
port SSH really uses. That is on the roadmap.

### Milestones 13 and 14, final check, 30 December 2026

One search over the releases of SSH clients in December 2026 (<https://github.com/Termix-SSH/Termix/releases>,
<https://github.com/binaricat/Netcatty/releases>). They named app lock, unpacking archives and local terminals, which are here. Not
taken over: serial consoles, which the brief excludes. No new candidate.
