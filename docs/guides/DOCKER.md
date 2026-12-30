# Docker

Open a server → **Docker**. The tab is there when the server has Docker or Podman.

If your user may not use Docker, VYRON says so and offers **Use sudo for Docker**. When a server has both programs, choose
at the top which one to look at.

## Containers

| I want to | Do this |
|---|---|
| start, stop, restart | select one or more, then the button |
| pause, end at once, rename, delete | right click, or **More** |
| read the log | select → **Logs** |
| type commands inside | select → **Shell** |
| see ports, variables, programs, everything Docker knows | double click |
| set memory, processors, restart policy | double click → **Limits** |
| copy files in or out | double click → **Copy files** |

- Values of variables are hidden until you choose **Show values**: they often contain passwords.
- Limits set here are lost when compose creates the container again. Put lasting ones in the compose file.
- Deleting a running container needs the choice to end it first.

## Stacks

VYRON lists the stacks Docker knows and the compose files it finds in home folders, `/opt`, `/srv`, `/var/www` and your project
folders. **Open a compose file** adds another one until you leave the tab.

| Button | What it runs |
|---|---|
| Start | `up -d` |
| Update | `pull`, `up -d`, then removes images without a name |
| Stop | `stop`; the containers stay |
| More → Take down | `down`; volumes and images stay |
| More → Take down and delete volumes | `down --volumes`; **the data is gone** |
| More → Create the containers again | `up -d --force-recreate` |

The output is in the dock under **Output**. **Actions** beside a service does the same for that service only.

**More → Edit** opens the compose file. When you save, Docker checks it first. If it complains, nothing is saved until you choose
**Save anyway**.

## Logs

Logs open in the dock under **Logs**, several at once.

- **Search** marks matches; **Regex** and **Only matches** narrow it down.
- Scroll up to stop following, **To the end** to follow again. **Pause** collects lines without showing them.
- **Time range**: `2h`, `30m`, or a date such as `2026-12-30T10:00`.
- The window keeps the last 5000 lines. **Save** writes the log to a file on your computer.

## Free disk space

1. **Docker → Disk use**.
2. Start with **Images without a name** and **Build cache**: nothing is lost.
3. **All unused images** also removes earlier versions you may want to go back to.
4. **Unused volumes** deletes data. The database of a stack that is taken down counts as unused.

Sizes of single volumes: **Volumes → Measure sizes**. It can take a while.

## When something is wrong

VYRON looks at the containers of connected servers every 30 seconds. One that is unhealthy, keeps restarting or was killed for
memory is listed on **Overview** and under **Needs attention** on the first page.
