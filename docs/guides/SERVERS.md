# Servers

## Add a server

1. Press **+** next to "Servers", or `Ctrl/Cmd+K` and type "add server".
2. Enter the host and the user name. Choose how to log in:
   - **Password**: leave it empty to be asked each time.
   - **Private key**: paste it or choose the file. OpenSSH, PEM and PuTTY keys work.
   - **SSH agent**: uses the agent running on this computer.
   - **Questions of the server**: for one-time codes.
3. **Save and connect**. The first time, VYRON shows the fingerprint of the server. Compare it with the one your provider
   shows, then **Trust and connect**.

## Import what you already have

**All servers → Import** reads `~/.ssh/config`. Servers you already saved are marked. Your file is not changed.

## Switch from a password to a key

Open the server, then **⋯ → Switch to key login**. VYRON creates a key, adds it to `~/.ssh/authorized_keys`, tests it, and
only then switches. The password keeps working on the server.

## One login for several servers

**All servers → Saved logins**. Choose it in the "Login" field of each server. Changing it changes all of them.

## Safety switches

| Switch | What it does |
|---|---|
| Production | Red marks everywhere; destructive actions need the name typed |
| Read-only | VYRON refuses every change on this server, and terminals |
| Administrator rights | Whether and how VYRON may use `sudo` |

## When it does not connect

| Message | What to do |
|---|---|
| "The server refused the login" | Check user name, password or key |
| "The host key has changed" | The server was reinstalled, or someone is in between. Find out before you replace the key |
| "The server could not be reached" | Host, port, network or firewall |

**Diagnostics** shows how far the connection came. It contains no password and can be copied.

A connection that breaks is repaired by itself (after 1, 2, 5, 10, then every 30 seconds). A refused login is never repeated.

## What did VYRON do?

**Activity** lists every command that ran on a server, without passwords and tokens.
