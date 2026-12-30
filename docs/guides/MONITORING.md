# Watching servers

## Live values

Open a server → **Overview**. CPU, memory, network and disk activity are read every 2 seconds, the other connected servers every
15 seconds. **Settings → Live data** changes both. Nothing is read while the window is hidden.

- The charts show the last half hour. Move the pointer over one to see the values of that moment in all of them.
- The small bars under the CPU chart are its cores.
- **Disk space** says when a disk will be full if it keeps growing like in the last minutes or hours.
- **Limits and faults** turns yellow where something needs a look.
- **About this server** is read once per connection; the arrow reads it again. Updates are those the server already knows of:
  VYRON does not refresh its package lists.

## Spikes and alerts

When a value stays above its limit for three samples, VYRON writes down when, how high, how long, the five largest programs, and
the last warnings in the system log. Click a spike under **Spikes** to see them. The charts mark the time in yellow.

Change the limits in **Settings → Alerts**:

| Field | Meaning |
|---|---|
| Warning, Critical | from this percentage |
| Well below | the spike is over when the value falls below this |
| After seconds | how long it has to last before you are told |

To be left alone about one server: edit it → **Mute alerts**. Spikes are still written down.

VYRON only watches while it runs and its window is visible. It is no replacement for monitoring that runs on the server.

## All servers

**Needs attention** lists overloaded servers, disks that fill up, failed services, security updates and needed restarts. Click a
line to go there. Only connected servers can be checked.

## Programs

Server → **Processes**. Click a heading to sort, type to filter. A double click shows the folder, limits and open files, and lets
you send other signals or change the priority.

- **Terminate** asks the program to end. **Kill** ends it at once: only when it does not react.
- Programs of other users need sudo; the question says so.
- VYRON refuses to end the programs of its own connection.

## What is using port 3000?

1. **Processes → Open ports**, type `3000`.
2. **Details** or **Terminate**.

Programs of other users are shown after **Show all programs with sudo**.
