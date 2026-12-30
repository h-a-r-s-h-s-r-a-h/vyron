# The test rig

VYRON is never tested against a real server. Integration tests start throw-away servers in local
Docker containers, talk to them, and remove them again. This guide shows how to run the rig, use it in a
test, poke at a server by hand, and clean up.

Code: `crates/vyron-testkit/`. Image definitions: `crates/vyron-testkit/docker/`.

## What the rig contains

| Server | Start it with | What it is for |
|---|---|---|
| Debian SSH server | `vyron_testkit::debian()` | GNU tools, bash, `sudo`, git, PAM (keyboard-interactive logins), PuTTY key tools, Docker CLI |
| Alpine SSH server | `vyron_testkit::alpine()` | BusyBox tools, no bash, no systemd: proves every remote script is portable |
| Docker server | `vyron_testkit::docker_server()` | SSH server with its own Docker engine, Podman and a local registry. Runs privileged; the engine of your computer is never used |
| Server with systemd | `vyron_testkit::systemd()` | Services, timers, Supervisor, PM2, logs |
| Git over HTTPS | `vyron_testkit::git_http()` | Private repositories with two different users, for the account popup and token tests |
| MySQL 8.4 | `vyron_testkit::mysql()` | Database feature |
| PostgreSQL 18 | `vyron_testkit::postgres()` | Database feature |

All passwords below are public test values. They exist only inside these containers.

### Logins on both SSH servers

| User | Password | sudo | Notes |
|---|---|---|---|
| `vyron` | `vyron-test-pw` | asks for the password | On Debian this user has a tool, `vmtool`, that is on `PATH` **only** in a login + interactive shell, the way version managers behave |
| `deploy` | `deploy-test-pw` | passwordless | |
| `plain` | `plain-test-pw` | none | |

Key logins: a test calls `server.generate_key(user, kind, passphrase)`. The key pair is created inside the container,
authorised for that user and handed to the test. No key is ever stored in the repository.

### Server with databases

`databases()` starts a Debian SSH server on which MariaDB, PostgreSQL and PHP are installed as services. Both have the user
`vyron` with the password `vyron-db-pw` and the database `vyrondb`. Redis runs there with the same password. `docker_on_disk()` is the server with its own Docker engine,
with room for large images; `load_image("postgres:18-alpine")` hands it an image of this computer.

### Server with systemd

`systemd()` starts a Debian SSH server on which systemd runs as the first process, without a privileged container. It has nginx,
PHP-FPM, fail2ban, network tools, cron, certbot, needrestart, Supervisor and PM2; Apache, Caddy, ufw and firewalld are there but switched off; and three units of its own: `ticker.service` writes
a line every second, `broken.service` always fails, `nightly.timer` runs at three in the morning.

### Git server

| Repository | Who may use it |
|---|---|
| `alpha.git` | `alice` (token `tok-alice-1111aaaa`) |
| `beta.git` | `bob` (token `tok-bob-2222bbbb`) |
| `shared.git` | both |
| `public.git` | anyone, no login |

Each repository starts with two commits on `main`, the tag `v1.0.0` and the branch `feature/login`.
The server uses HTTPS with a certificate from a throw-away authority created when the container starts;
`git.trust_on(&ssh_server)` makes an SSH test server trust it. The git server is reachable only from other rig
containers, under the name `git.hostname()` returns.

### Databases

User `vyron`, password `vyron-db-pw`, database `vyrondb`; admin password `root-db-pw`.

## 1. Requirements

1. Docker is installed and its daemon runs.
2. Your user may run `docker` without `sudo` (`docker version` prints a server version).
3. About 1.5 GB of disk for the images. The first run downloads and builds them (a few minutes); later runs start in seconds.

## 2. Run the rig's own tests

```sh
cargo test -p vyron-testkit --test rig_smoke
```

Expected: `test result: ok. 9 passed`. These tests prove the rig works, so that a failing feature test means a
broken feature and not a broken rig.

Without Docker each test prints `SKIPPED: this test needs the Docker test rig …` and passes. To turn that skip into
a failure (CI does this), set:

```sh
VYRON_REQUIRE_RIG=1 cargo test
```

## 3. Use the rig in a test

```rust
use vyron_testkit::{accounts, require_rig};

#[test]
fn lists_the_home_folder() {
    require_rig!();                                // skip loudly when Docker is missing
    let server = vyron_testkit::debian().unwrap();  // a fresh server for this test

    // Connect the code under test to server.host() : server.port()
    // with accounts::VYRON.name / accounts::VYRON.password.

    // Arrange or check things on the server without going through SSH:
    let out = server.exec_as(accounts::VYRON.name, "ls -a ~").unwrap();
    assert!(out.stdout.contains(".bashrc"));
}   // the server is removed here
```

Rules:

- One test, one fresh server. Tests run in parallel and never share state.
- A test that must work on both userlands runs once with `debian()` and once with `alpine()`.
- `exec_root` and `exec_as` run a POSIX `sh` script inside the container. Use them only to set a scene and to check
  results. The code under test must go through SSH.
- Useful helpers: `host_key_fingerprints()`, `stop_sshd()` / `start_sshd()` (a server that dies and comes back),
  `rotate_host_keys()` (a changed host key), `git.add_commit(...)`, `git.rev_parse(...)`.

## 4. How containers are cleaned up

- Every container is started with `docker run --rm -i` and the test process holds its standard input open. The
  container's start script ends when that pipe closes. So a container disappears when its test finishes, **and also
  when the test process crashes or is killed**. One of the smoke tests kills its own helper process to prove this.
- As a second net, each test process first removes rig containers whose owning process no longer exists.
- Images are tagged with a hash of their definition. Change a Dockerfile and the image is rebuilt on the next run;
  the outdated image is removed.

## 5. Safety

- Everything the rig creates carries the label `vyron-test=1` (containers, images, the network `vyron-test-net`),
  and the rig only ever removes things that carry it. Other containers on your machine are never touched.
- Ports are published on `127.0.0.1` only, on random free ports.
- The fixed passwords are harmless because nothing is reachable from outside your machine.

## 6. Start a server by hand

Useful for trying a command on Alpine or Debian before putting it into VYRON.

```sh
# build (use alpine-ssh for the BusyBox server)
docker build -t vyron-test/debian-ssh:manual crates/vyron-testkit/docker/debian-ssh

# start; it keeps running until you remove it
docker run -d --rm --name vyron-test-manual --label vyron-test=1 \
  -e VYRON_RIG_KEEPALIVE=forever -p 127.0.0.1::22 vyron-test/debian-ssh:manual

# which port did it get?
docker port vyron-test-manual 22

# a root shell inside it (no SSH involved)
docker exec -it vyron-test-manual sh

# remove it when you are done
docker rm -f vyron-test-manual
docker rmi vyron-test/debian-ssh:manual
```

### Drive the real app against it

This starts the built app on a virtual screen, connects to the server with the keyboard, visits every view, edits a file, and
saves a picture of each step.

```sh
# the address of the container, not of a published port
docker inspect vyron-test-manual --format '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}'

node scripts/desktop/run.mjs xvfb-run -a -s "-screen 0 1280x800x24" dbus-run-session \
  sh scripts/desktop/server-check.sh target/desktop/release/vyron-app target/pictures <address>
```

Use it only with a container of the rig. The server with databases needs `docker run -d -i`: it lives while its input is open.

## 7. See and remove everything the rig created

```sh
docker ps -a   --filter label=vyron-test=1      # containers (normally none between test runs)
docker images  --filter label=vyron-test=1      # images
docker network ls --filter label=vyron-test=1   # the shared network

# remove all of it (only labelled items):
docker ps -aq --filter label=vyron-test=1 | xargs -r docker rm -f
docker images -q --filter label=vyron-test=1 | xargs -r docker rmi -f
docker network rm vyron-test-net
```

The stock `mysql:8.4` and `postgres:18-alpine` images are not labelled (they are not ours); remove them with
`docker rmi` if you want the disk space back.

## 8. Add a tool or change a server

1. Edit the `Dockerfile` (or another file) in `crates/vyron-testkit/docker/<image>/`.
2. Run the smoke tests. The image is rebuilt automatically because its hash changed.
3. If tests rely on the new tool, add it to the tool list checked in `crates/vyron-testkit/tests/rig_smoke.rs`.

## Troubleshooting

| Symptom | Cause and fix |
|---|---|
| `SKIPPED: this test needs the Docker test rig` | Docker is not running or your user may not use it. `docker version` must print a server version |
| `container … (waiting for …) failed` with text from the container | The container stopped by itself; the text is its error output. Fix the image's start script |
| `timed out waiting for …` | The server did not become ready in time (40 s; 120 s for databases). Run the image by hand (section 6) and look at `docker logs` |
| The first run is slow | Images are being downloaded and built. Later runs take seconds |
| A port clash | Not possible: ports are chosen by Docker from the free ones |

## What has been verified

Verified on Linux (Docker 29.10): all nine smoke tests pass; containers are removed on drop and when the owning
process is killed; ports are loopback-only.

Not verified: Docker Desktop on macOS and Windows. The clean-up of containers left by dead processes checks
`/proc`, so on those systems only the "standard input closes" mechanism applies.
