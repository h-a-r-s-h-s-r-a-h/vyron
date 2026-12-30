# Web server, certificates, cron, firewall, updates, power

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

## Updates

1. **More → Updates** lists what the server already knows. **Look for new ones** asks the sources (`apt-get update` or the like).
2. **Install** opens a terminal and types the command. You watch it and answer its questions.
3. Afterwards the page says whether the server needs a restart, and which services still run old versions.

## Restart or shut down

**More → Power**. You type the name of the server, always. After a restart VYRON connects again by itself. A server that was shut
down can only be switched on elsewhere.
