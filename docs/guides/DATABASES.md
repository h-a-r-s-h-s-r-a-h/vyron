# Databases and tunnels

## Look into a database

1. Open the server and choose **Database**. VYRON lists MySQL, MariaDB, PostgreSQL, MongoDB and Redis that run on the
   server or in a container.
2. Choose one. For a container, VYRON logs in with the variables the container was started with. For a service of the server,
   press **Log in** once:
   - **User and password**, or
   - **Administrator of the server**: `root` of MySQL or `postgres` of PostgreSQL, through sudo. No password is needed.
3. The login is tried first and saved only when it works.

You then see the version, the open connections and the size of each database.

A database on another machine: press **Add** and enter the address **as the server sees it**.

## Open it in Adminer

Press **Open in Adminer**. A window opens with the address and the user filled in. Type the password there: VYRON never puts it
into a web address.

What happens on the server:

1. Adminer starts, with Docker when it is there, otherwise with PHP. The first start downloads it.
2. It listens on `127.0.0.1` only. VYRON checks that, and stops it at once if it listens anywhere else.
3. The window reaches it through the SSH connection.
4. It ends when you close the window, disconnect, lock or quit VYRON, or do not use it for 30 minutes. If the connection broke
   first, the next connection cleans up. Without that it ends by itself after a day.

Neither Docker nor PHP on the server? Use a tunnel and a program on this computer.

On a server marked read-only the button is off, because Adminer can change everything.

## Use a program on this computer

Press **Open a tunnel** and give your program the address that appears, for example `127.0.0.1:49210`, with the usual user and
password. MongoDB and Redis work this way only.

## Look at Redis or MongoDB

Choose it and press **Log in**. Redis without a password: leave both fields empty. You see version, connections, and what is in
it. VYRON only reads; it does not back up these two. The server or container needs `redis-cli` or `mongosh`. For everything else
open a tunnel.

## Back up

1. Choose a database in the list and press **Back up**.
2. Choose where to save it. The file ends in `.sql.gz` and stays on **this computer**; nothing is written on the server.
3. **Output** shows how much has arrived. A backup that fails leaves an older file with the same name as it was.

## Restore

1. Choose the database and press **Restore**.
2. Choose a `.sql` or `.sql.gz` file.
3. Read the question. Tables in the backup replace those in the database. On a production server you type the name.

PostgreSQL takes a backup whole or not at all. MySQL cannot do that: when a restore stops in the middle, part of it is already
there. **Make a backup first.**

## Tunnels

**Tunnels → New tunnel**. Three directions:

| Direction | Use it for |
|---|---|
| From this computer to the server | an admin page or a database that only the server can reach |
| From the server to this computer | showing the server something that runs here, such as a webhook receiver |
| Proxy through the server (SOCKS) | a browser that should use the network of the server |

- Leave the port on this computer empty to get a free one.
- **It is a web page** adds **Open in browser**.
- **Start when the server is connected** starts it by itself.
- After a broken connection a tunnel comes back on the same port. After a refused login VYRON does not try again.
- Ports on this computer are open to this computer only. There is no switch for that.

For a container: **Docker →** right-click it **→ Open port … in the browser**.

## When something does not work

| You see | Do this |
|---|---|
| *This server allows no tunnels* | set `AllowTcpForwarding yes` in `/etc/ssh/sshd_config` and reload SSH |
| *Port … of this computer is already used* | choose another port, or leave it empty |
| *The database did not accept the login* | press **Login** and check user and password |
| *Containers could not be looked at* | press **Use sudo for them** |
| the backup program is older than the database | install the matching client, such as `postgresql-client-18` |
| a port for other computers is reachable only on the server | set `GatewayPorts clientspecified` in the SSH server |
