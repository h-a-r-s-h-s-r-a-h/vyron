# The More tab: web server, security, users, disks, network, updates

Open the server and choose **More**. In a narrow window the tab may be behind the **…** next to the others. Changes use sudo; a
line at the top right says so. On a read-only server the buttons that change something are off.

## Change the configuration of a web server

1. **More → Web server** lists nginx, Apache, Caddy, PHP-FPM and the SSH server with their sites and files.
2. Press **Edit** next to a site or file. It opens in the editor.
3. Press Ctrl+S. VYRON saves the file and runs the test of that program.
   - The test found a mistake: the old content is put back, and the reason stands above the text. Correct it and save again.
     **Save anyway** keeps your text although the test fails.
   - The test found none: a message offers **Reload now**. Until then the program works with the old configuration.

**Test and reload** does the same without an edit. A configuration that fails its test is never loaded.

**Whole configuration** shows everything the program reads, with all included files.

## Switch a site off

Press **Switch off** next to it. The link in `sites-enabled` is removed and the web server reloads. The file stays, so
**Switch on** brings it back. This exists only where the server has `sites-available` and `sites-enabled`.

## Certificates

1. **More → Certificates** lists the files the web servers use, and those of certbot. The one that ends first comes first.
2. Certbot's folder can only be read by root: press **Show all with sudo**.
3. **Try a renewal** is `certbot renew --dry-run`. It changes nothing. **Renew** renews what ends within 30 days.
4. To see what visitors get, enter the address under **What a site shows to visitors** and press **Look**. This also finds a web
   server that was not reloaded after a renewal.

**All servers** warns 14 days before a certificate ends.

## Cron

1. **More → Cron** shows your own jobs. **root, with sudo** shows those of root. Below are the files in `/etc/cron.d` and
   `/etc/crontab`, which open in the editor.
2. **New job**: write the schedule, or choose an often used one. The line below says it in words and names the next runs, by the
   clock of the server.
3. **Switch off** keeps the job as a comment. **More → Run now** runs it and shows its output.
4. **Edit as text** shows the whole list. Every line is checked before anything is saved.

If somebody changed the list meanwhile, nothing is saved; press **Read again**.

## Firewall

VYRON works with ufw, or with firewalld where that runs.

1. **More → Firewall → New rule**: what to do, the port or range (`6000:6007`), the protocol, and who it is for (empty means
   everybody).
2. Behind each port stands the program that listens on it now.
3. **Switch on** checks first that SSH gets in. If no rule allows it, VYRON offers to add one. VYRON refuses every change that
   would close the port you are connected through.

Two things to know: Docker opens the ports of containers past ufw. And the firewall of your hosting provider, in its web panel,
is a second one that VYRON cannot see.

## Security

1. **More → Security** looks for common mistakes: logins of root, passwords for SSH, no firewall, databases open to everybody,
   secret files that every user can read, missing security updates. What to fix stands at the top, with how.
2. **Check everything with sudo** looks where only root may.
3. **Show who is shut out** lists the addresses fail2ban blocks. Press an address to let it in again, for example when a customer
   is locked out. To shut one out, enter it below. VYRON refuses the address you come from.

The check-up changes nothing. It does not find an intruder.

## Users and login keys

1. **More → Users** shows who is logged in now. **Disconnect** ends a login; the one of VYRON is protected.
2. **Login keys** next to a user lists the public keys that may log in. Paste a new one and press **Add the key**, or remove one.
   Keep one way in: removing the key VYRON uses shuts VYRON out.
3. **Read everything with sudo** also shows locked and expired accounts, and failed logins.

## Find out what fills the disk

1. **More → Disks** shows each file system and how full it is.
2. Under **What is large** enter a folder, for example `/`, and press **Measure**. Click a folder to go into it. Click a file to
   see it in **Files**.
3. **Look what can go** shows the size of downloaded packages, the journal and old packed logs. Each has its own question before
   anything is deleted.
4. Is the disk full although the folders are small? Look under **Deleted files that still take room**, and restart the program
   named there.

If you change `/etc/fstab`, look at this page before you restart the server: it says when the file has mistakes.

## Test the network from the server

**More → Network**: choose a tool, enter a name or address, press **Start**.

- **Ping**: does it answer at all?
- **Test a port**: can this server reach that port, for example the database of another server?
- **Look up a name**: what this server gets for a name. Useful after a change of DNS.
- **Ask a web address**: the answer of the web server and how long each step took.
- **Trace the route**: the way there. The server needs `traceroute`, `tracepath` or `mtr`.

Below are the addresses, routes and resolvers of the server.

## Name, time and installed tools

**More → System** changes the name and the time zone. It warns when the clock is wrong: that breaks logins and certificates.
**Installed tools** names the versions of Node, PHP, Python and others that a login of your user finds.

## Updates

1. **More → Updates** lists what the server already knows. **Look for new ones** asks the sources (`apt-get update` or the like).
2. **Install** opens a terminal and types the command. You watch it and answer its questions.
3. Afterwards the page says whether the server needs a restart, and which services still run old versions.

## Restart or shut down

**More → Power**. You type the name of the server, always. After a restart VYRON connects again by itself. A server that was shut
down can only be switched on elsewhere.
