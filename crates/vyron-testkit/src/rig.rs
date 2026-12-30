//! The rig's servers: how they start, how tests talk to them, how they go away.

use std::fs::{self, File};
use std::io::Read as _;
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::docker::{self, ExecOutput, LABEL, NETWORK, RigError};

/// Long, because all tests together keep Docker busy.
const START_TIMEOUT: Duration = Duration::from_secs(120);
const POLL: Duration = Duration::from_millis(100);

/// Whether the rig can run on this machine (a Docker daemon answers).
pub fn available() -> bool {
    docker::daemon_status().is_ok()
}

/// Like [`available`], but explains a `false` on standard error, and panics
/// instead when `VYRON_REQUIRE_RIG=1` so that CI cannot silently skip.
#[allow(
    clippy::print_stderr,
    reason = "the notice is the whole point of this function"
)]
pub fn available_or_explain() -> bool {
    match docker::daemon_status() {
        Ok(()) => true,
        Err(why) => {
            assert!(
                std::env::var("VYRON_REQUIRE_RIG").map_or(true, |value| value != "1"),
                "VYRON_REQUIRE_RIG=1 but the test rig cannot run: {why}"
            );
            eprintln!(
                "SKIPPED: this test needs the Docker test rig, which is not available here ({why})."
            );
            false
        }
    }
}

fn prepare() -> Result<(), RigError> {
    docker::daemon_status()
        .clone()
        .map_err(RigError::DockerUnavailable)?;
    docker::remove_stale_containers();
    docker::ensure_network()
}

/// Wraps a value in single quotes for `sh`. Rig-internal; the product has its
/// own quoting function in `vyron-core`.
fn sh_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

// ---------------------------------------------------------------------------
// Containers
// ---------------------------------------------------------------------------

#[derive(Debug)]
struct Container {
    name: String,
    alias: String,
    /// Holding the `docker run -i` process keeps the pipe to the container's
    /// standard input open; the container stops when that pipe closes.
    keepalive: Mutex<Option<Child>>,
    log: PathBuf,
}

impl Container {
    fn start(
        kind: &str,
        image: &str,
        options: &[String],
        command: &[String],
    ) -> Result<Self, RigError> {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let pid = std::process::id();
        let number = COUNTER.fetch_add(1, Ordering::Relaxed);
        let name = format!("vyron-test-{pid}-{number}-{kind}");
        let alias = format!("{kind}-{pid}-{number}.vyron.test");
        let log = std::env::temp_dir().join(format!("{name}.log"));

        let mut run = Command::new("docker");
        run.args(["run", "--rm", "-i", "--name", &name])
            .args(["--hostname", &format!("rig-{kind}")])
            .args([
                "--label",
                LABEL,
                "--label",
                &format!("vyron-test.pid={pid}"),
            ])
            .args(["--network", NETWORK, "--network-alias", &alias])
            .args(options)
            .arg(image)
            .args(command)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(File::create(&log)?);
        let mut child = run
            .spawn()
            .map_err(|error| RigError::DockerUnavailable(error.to_string()))?;

        let deadline = Instant::now() + START_TIMEOUT;
        loop {
            if let Ok(state) = docker::run(&["inspect", "--format", "{{.State.Running}}", &name])
                && state.trim() == "true"
            {
                break;
            }
            if let Some(status) = child.try_wait()? {
                let stderr = fs::read_to_string(&log).unwrap_or_default();
                let _ = fs::remove_file(&log);
                return Err(RigError::Command {
                    command: format!("docker run {image}"),
                    status: status.code(),
                    stderr,
                });
            }
            if Instant::now() > deadline {
                let _ = child.kill();
                let _ = child.wait();
                let _ = docker::run(&["rm", "-f", &name]);
                return Err(RigError::Timeout(format!("container {name} to start")));
            }
            sleep(POLL);
        }

        Ok(Self {
            name,
            alias,
            keepalive: Mutex::new(Some(child)),
            log,
        })
    }

    fn exec(&self, user: Option<&str>, script: &str) -> Result<ExecOutput, RigError> {
        let mut args: Vec<String> = vec!["exec".into(), "-i".into()];
        if let Some(user) = user {
            args.extend(["-u".into(), user.into()]);
            if user != "root" && user != "www-data" {
                args.extend(["-e".into(), format!("HOME=/home/{user}")]);
                args.extend(["-w".into(), format!("/home/{user}")]);
            }
        }
        args.extend([self.name.clone(), "sh".into(), "-s".into()]);
        let borrowed: Vec<&str> = args.iter().map(String::as_str).collect();
        docker::run_with_input(&borrowed, script.as_bytes())
    }

    fn host_port(&self, container_port: u16) -> Result<u16, RigError> {
        let listing = docker::run(&["port", &self.name, &format!("{container_port}/tcp")])?;
        listing
            .lines()
            .filter_map(|line| line.rsplit_once(':'))
            .find_map(|(_, port)| port.trim().parse().ok())
            .ok_or_else(|| RigError::Other(format!("no published port in {listing:?}")))
    }

    fn wait_until(
        &self,
        what: &str,
        timeout: Duration,
        mut ready: impl FnMut() -> bool,
    ) -> Result<(), RigError> {
        let deadline = Instant::now() + timeout;
        while !ready() {
            if let Some(status) = self.exit_status() {
                // The container stopped by itself: say why instead of timing out.
                return Err(RigError::Command {
                    command: format!("container {} (waiting for {what})", self.name),
                    status,
                    stderr: fs::read_to_string(&self.log).unwrap_or_default(),
                });
            }
            if Instant::now() > deadline {
                return Err(RigError::Timeout(format!("{what} in {}", self.name)));
            }
            sleep(POLL);
        }
        Ok(())
    }

    /// `Some(code)` when the container's main process has already ended.
    fn exit_status(&self) -> Option<Option<i32>> {
        let mut guard = self
            .keepalive
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let child = guard.as_mut()?;
        child.try_wait().ok().flatten().map(|status| status.code())
    }
}

impl Drop for Container {
    fn drop(&mut self) {
        let _ = docker::run(&["rm", "-f", &self.name]);
        let child = self
            .keepalive
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(mut child) = child {
            let _ = child.kill();
            let _ = child.wait();
        }
        let _ = fs::remove_file(&self.log);
    }
}

// ---------------------------------------------------------------------------
// SSH servers
// ---------------------------------------------------------------------------

/// Which userland an SSH test server runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flavor {
    /// Debian with GNU tools, bash, sudo, git, PAM (keyboard-interactive works).
    Debian,
    /// Alpine with BusyBox and no bash.
    Alpine,
    /// Alpine with a Docker daemon of its own and Podman.
    Docker,
    /// Debian with MariaDB, PostgreSQL and PHP as services.
    Databases,
    /// Debian with systemd, web servers, cron, a firewall, Supervisor and PM2.
    Systemd,
}

/// A login that exists on the SSH test servers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Account {
    pub name: &'static str,
    pub password: &'static str,
}

/// Key algorithms the rig can generate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyKind {
    Ed25519,
    Rsa,
    Ecdsa,
}

/// A key pair generated on a test server and already authorised for a user.
#[derive(Debug, Clone)]
pub struct GeneratedKey {
    /// Private key in OpenSSH format (encrypted when a passphrase was given).
    pub private_openssh: String,
    /// Public key as one `authorized_keys` line.
    pub public_line: String,
    /// The same private key in PuTTY format (Debian server only).
    pub private_ppk: Option<String>,
}

/// A running SSH test server, reachable at `127.0.0.1:<port>`.
#[derive(Debug)]
pub struct SshServer {
    container: Container,
    flavor: Flavor,
    port: u16,
}

/// Starts a fresh Debian SSH server.
pub fn debian() -> Result<SshServer, RigError> {
    SshServer::start(Flavor::Debian)
}

/// Starts a fresh Alpine (BusyBox) SSH server.
pub fn alpine() -> Result<SshServer, RigError> {
    SshServer::start(Flavor::Alpine)
}

/// Starts a fresh SSH server with its own Docker daemon. It is privileged, because a daemon
/// inside a container needs that; the containers of this computer stay out of its reach.
pub fn docker() -> Result<SshServer, RigError> {
    SshServer::start(Flavor::Docker)
}

/// Like [`docker`], with room for large images: they would not fit into memory.
pub fn docker_on_disk() -> Result<SshServer, RigError> {
    SshServer::start_with(Flavor::Docker, true)
}

/// Starts a fresh Debian SSH server on which systemd manages the services.
pub fn systemd() -> Result<SshServer, RigError> {
    let server = SshServer::start(Flavor::Systemd)?;
    // The first units may still be starting; one of them fails on purpose.
    server
        .exec_root("systemctl is-system-running --wait >/dev/null 2>&1; true")?
        .into_stdout()?;
    Ok(server)
}

/// Starts a fresh Debian SSH server that also runs MariaDB and PostgreSQL. Both have the user
/// and database of [`Database`].
pub fn databases() -> Result<SshServer, RigError> {
    SshServer::start(Flavor::Databases)
}

impl SshServer {
    fn start(flavor: Flavor) -> Result<Self, RigError> {
        Self::start_with(flavor, false)
    }

    fn start_with(flavor: Flavor, on_disk: bool) -> Result<Self, RigError> {
        prepare()?;
        let (kind, image_name) = match flavor {
            Flavor::Debian => ("debian", "debian-ssh"),
            Flavor::Alpine => ("alpine", "alpine-ssh"),
            Flavor::Docker => ("docker", "docker-ssh"),
            Flavor::Databases => ("databases", "database-ssh"),
            Flavor::Systemd => ("systemd", "systemd-ssh"),
        };
        let image = docker::ensure_image(image_name)?;
        let mut options = vec!["-p".to_owned(), "127.0.0.1::22".to_owned()];
        if flavor == Flavor::Docker {
            options.push("--privileged".to_owned());
            if !on_disk {
                // Faster, and nothing waits for the disk of this computer.
                options.extend(["--tmpfs", "/var/lib/docker"].map(str::to_owned));
            }
        }
        if flavor == Flavor::Systemd {
            // systemd manages the groups of its own container only, and firewalls its network.
            options.extend(
                [
                    "--cap-add",
                    "NET_ADMIN",
                    "--security-opt",
                    "writable-cgroups=true",
                    "--cgroupns",
                    "private",
                    "--tmpfs",
                    "/run",
                    "--tmpfs",
                    "/run/lock",
                    "--tmpfs",
                    "/tmp",
                ]
                .map(str::to_owned),
            );
        }
        let container = Container::start(kind, &image, &options, &[])?;
        let port = container.host_port(22)?;
        let server = Self {
            container,
            flavor,
            port,
        };
        server.wait_for_banner()?;
        Ok(server)
    }

    pub fn flavor(&self) -> Flavor {
        self.flavor
    }

    /// Always the loopback address: the rig never listens anywhere else.
    pub fn host(&self) -> &'static str {
        "127.0.0.1"
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// The name other rig containers use to reach this server.
    pub fn internal_host(&self) -> &str {
        &self.container.alias
    }

    pub fn container_name(&self) -> &str {
        &self.container.name
    }

    /// Runs a POSIX `sh` script as root, outside SSH (for test set-up and checks).
    pub fn exec_root(&self, script: &str) -> Result<ExecOutput, RigError> {
        self.container.exec(None, script)
    }

    /// Runs a POSIX `sh` script as `user`, outside SSH.
    pub fn exec_as(&self, user: &str, script: &str) -> Result<ExecOutput, RigError> {
        self.container.exec(Some(user), script)
    }

    /// Gives an image of this computer to the server's own Docker daemon, which so needs no
    /// internet. It is fetched when this computer does not have it yet.
    pub fn load_image(&self, image: &str) -> Result<(), RigError> {
        ensure_pulled(image)?;
        let mut save = Command::new("docker")
            .args(["save", image])
            .stdout(Stdio::piped())
            .spawn()?;
        let content = save
            .stdout
            .take()
            .ok_or_else(|| RigError::Other("docker save has no output".to_owned()))?;
        let load = Command::new("docker")
            .args(["exec", "-i", &self.container.name, "docker", "load", "-q"])
            .stdin(content)
            .output()?;
        save.wait()?;
        if load.status.success() {
            Ok(())
        } else {
            Err(RigError::Command {
                command: format!("docker load {image}"),
                status: load.status.code(),
                stderr: String::from_utf8_lossy(&load.stderr).into_owned(),
            })
        }
    }

    /// Generates a key pair on the server, authorises it for `user` and
    /// returns it. Nothing is written to the repository or the host.
    pub fn generate_key(
        &self,
        user: &str,
        kind: KeyKind,
        passphrase: Option<&str>,
    ) -> Result<GeneratedKey, RigError> {
        let algorithm = match kind {
            KeyKind::Ed25519 => "-t ed25519",
            KeyKind::Rsa => "-t rsa -b 3072",
            KeyKind::Ecdsa => "-t ecdsa -b 256",
        };
        let pass = passphrase.unwrap_or("");
        let ppk = match (self.flavor, passphrase) {
            (Flavor::Alpine | Flavor::Docker | Flavor::Databases | Flavor::Systemd, _) => {
                String::new()
            }
            (Flavor::Debian, None) => {
                r#"puttygen "$dir/key" -O private -o "$dir/key.ppk""#.to_owned()
            }
            (Flavor::Debian, Some(_)) => concat!(
                r#"printf '%s' "$pass" > "$dir/pass"; "#,
                r#"puttygen "$dir/key" --old-passphrase "$dir/pass" "#,
                r#"--new-passphrase "$dir/pass" -O private -o "$dir/key.ppk""#
            )
            .to_owned(),
        };
        let script = format!(
            r#"set -eu
user={user}
pass={pass}
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
ssh-keygen -q {algorithm} -N "$pass" -C rig-test-key -f "$dir/key"
home=$(awk -F: -v u="$user" '$1 == u {{ print $6 }}' /etc/passwd)
mkdir -p "$home/.ssh"
cat "$dir/key.pub" >> "$home/.ssh/authorized_keys"
chmod 700 "$home/.ssh"
chmod 600 "$home/.ssh/authorized_keys"
chown -R "$user:$(id -gn "$user")" "$home/.ssh"
{ppk}
echo '=====PUBLIC====='
cat "$dir/key.pub"
echo '=====PRIVATE====='
cat "$dir/key"
if [ -f "$dir/key.ppk" ]; then echo '=====PPK====='; cat "$dir/key.ppk"; fi
"#,
            user = sh_quote(user),
            pass = sh_quote(pass),
        );
        let output = self.exec_root(&script)?.into_stdout()?;
        let section = |marker: &str| -> Option<String> {
            let start = output.find(marker)? + marker.len();
            let rest = &output[start..];
            let end = rest.find("=====").unwrap_or(rest.len());
            Some(rest[..end].trim_start_matches('\n').to_owned())
        };
        let (Some(public), Some(private)) =
            (section("=====PUBLIC====="), section("=====PRIVATE====="))
        else {
            return Err(RigError::Other(format!(
                "unexpected key generator output: {output:?}"
            )));
        };
        Ok(GeneratedKey {
            private_openssh: private,
            public_line: public.trim().to_owned(),
            private_ppk: section("=====PPK====="),
        })
    }

    /// SHA-256 fingerprints (`SHA256:…`) of the server's current host keys.
    pub fn host_key_fingerprints(&self) -> Result<Vec<String>, RigError> {
        let output = self
            .exec_root("for key in /etc/ssh/ssh_host_*_key.pub; do ssh-keygen -l -E sha256 -f \"$key\"; done")?
            .into_stdout()?;
        Ok(output
            .lines()
            .filter_map(|line| line.split_whitespace().nth(1))
            .map(str::to_owned)
            .collect())
    }

    /// Kills the SSH daemon and every session, as if the server had died.
    pub fn stop_sshd(&self) -> Result<(), RigError> {
        // pkill exits 1 when nothing matched; that is fine here.
        self.exec_root("pkill -KILL -f '^sshd' || true")?;
        Ok(())
    }

    /// Starts the SSH daemon again after [`Self::stop_sshd`].
    pub fn start_sshd(&self) -> Result<(), RigError> {
        docker::run(&[
            "exec",
            "-d",
            &self.container.name,
            "/usr/sbin/sshd",
            "-D",
            "-e",
        ])?;
        self.wait_for_banner()
    }

    /// Replaces every host key, as an impostor (or a reinstalled server) would.
    pub fn rotate_host_keys(&self) -> Result<(), RigError> {
        self.stop_sshd()?;
        self.exec_root("set -eu; rm -f /etc/ssh/ssh_host_*; ssh-keygen -A >/dev/null 2>&1")?
            .into_stdout()?;
        self.start_sshd()
    }

    fn wait_for_banner(&self) -> Result<(), RigError> {
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, self.port));
        self.container
            .wait_until("the SSH banner", START_TIMEOUT, || {
                let Ok(mut stream) = TcpStream::connect_timeout(&address, Duration::from_secs(1))
                else {
                    return false;
                };
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                let mut banner = [0_u8; 4];
                stream.read_exact(&mut banner).is_ok() && &banner == b"SSH-"
            })
    }
}

// ---------------------------------------------------------------------------
// Git over HTTPS
// ---------------------------------------------------------------------------

/// A login on the git test server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GitAccount {
    pub username: &'static str,
    pub token: &'static str,
}

/// A running git server (HTTPS, basic auth). Reachable only from other rig
/// containers, under [`GitHttp::hostname`].
///
/// Repositories: `alpha` (alice only), `beta` (bob only), `shared` (any valid
/// user), `public` (no login). Each starts with two commits on `main`, the tag
/// `v1.0.0` and the branch `feature/login`.
#[derive(Debug)]
pub struct GitHttp {
    container: Container,
}

/// Starts a fresh git server.
pub fn git_http() -> Result<GitHttp, RigError> {
    prepare()?;
    let image = docker::ensure_image("git-http")?;
    // The TLS certificate must name this container's unique alias, which only
    // exists once the container runs; `configure_hostname` issues it then.
    let container = Container::start("git", &image, &[], &[])?;
    let server = GitHttp { container };
    server.configure_hostname()?;
    Ok(server)
}

impl GitHttp {
    fn configure_hostname(&self) -> Result<(), RigError> {
        // The entrypoint generated a certificate for its default name; make a
        // new one for this container's unique alias and restart the web server.
        let script = format!(
            r#"set -eu
host={host}
cd /srv/tls
openssl req -newkey rsa:2048 -nodes -subj "/CN=$host" -keyout server.key -out server.csr >/dev/null 2>&1
printf 'subjectAltName=DNS:%s\n' "$host" > ext.cnf
openssl x509 -req -in server.csr -CA /srv/ca/ca.crt -CAkey /srv/ca/ca.key -CAcreateserial \
  -days 825 -extfile ext.cnf -out server.crt >/dev/null 2>&1
set +u
. /etc/apache2/envvars
set -u
VYRON_GIT_HOSTNAME="$host" apache2 -k graceful >/dev/null 2>&1
"#,
            host = sh_quote(&self.container.alias),
        );
        // Told to reload while it is still starting, the web server would fail.
        self.container
            .wait_until("the web server", START_TIMEOUT, || {
                self.container
                    .exec(None, "curl -sk -o /dev/null https://127.0.0.1/")
                    .is_ok_and(|o| o.success())
            })?;
        self.container.exec(None, &script)?.into_stdout()?;
        let probe = format!(
            "curl -s --cacert /srv/ca/ca.crt --resolve {host}:443:127.0.0.1 -o /dev/null \
             -w '%{{http_code}}' 'https://{host}/public.git/info/refs?service=git-upload-pack'",
            host = self.container.alias,
        );
        self.container
            .wait_until("git over HTTPS", START_TIMEOUT, || {
                self.container
                    .exec(None, &probe)
                    .is_ok_and(|output| output.stdout.trim() == "200")
            })
    }

    /// Host name other rig containers use; the TLS certificate is issued for it.
    pub fn hostname(&self) -> &str {
        &self.container.alias
    }

    /// `https://<host>/<repo>.git`
    pub fn https_url(&self, repo: &str) -> String {
        format!("https://{}/{repo}.git", self.hostname())
    }

    /// `git@<host>:<repo>.git`, the SSH form of the same repository.
    pub fn ssh_form_url(&self, repo: &str) -> String {
        format!("git@{}:{repo}.git", self.hostname())
    }

    /// The rig's certificate authority, PEM encoded.
    pub fn ca_certificate(&self) -> Result<String, RigError> {
        self.container
            .exec(None, "cat /srv/ca/ca.crt")?
            .into_stdout()
    }

    /// Makes `server` trust this git server's certificate.
    pub fn trust_on(&self, server: &SshServer) -> Result<(), RigError> {
        let certificate = self.ca_certificate()?;
        let script = format!(
            "set -eu\nmkdir -p /usr/local/share/ca-certificates\n\
             cat > /usr/local/share/ca-certificates/vyron-test-rig.crt <<'RIG_CA'\n{certificate}RIG_CA\n\
             update-ca-certificates >/dev/null 2>&1\n"
        );
        server.exec_root(&script)?.into_stdout()?;
        Ok(())
    }

    /// Adds a commit on the server side and returns its hash.
    pub fn add_commit(
        &self,
        repo: &str,
        branch: &str,
        file: &str,
        content: &str,
        message: &str,
    ) -> Result<String, RigError> {
        let script = format!(
            "rig-add-commit {} {} {} {} {}",
            sh_quote(repo),
            sh_quote(branch),
            sh_quote(file),
            sh_quote(content),
            sh_quote(message),
        );
        Ok(self
            .container
            .exec(Some("www-data"), &script)?
            .into_stdout()?
            .trim()
            .to_owned())
    }

    /// Hash of `reference` (branch or tag) in `repo` on the server.
    pub fn rev_parse(&self, repo: &str, reference: &str) -> Result<String, RigError> {
        let script = format!(
            "git -C {} rev-parse {}",
            sh_quote(&format!("/srv/git/{repo}.git")),
            sh_quote(reference)
        );
        Ok(self
            .container
            .exec(Some("www-data"), &script)?
            .into_stdout()?
            .trim()
            .to_owned())
    }
}

// ---------------------------------------------------------------------------
// Databases
// ---------------------------------------------------------------------------

/// Which database engine a [`Database`] runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatabaseKind {
    MySql,
    Postgres,
}

/// A running test database. Published on `127.0.0.1:<port>` and reachable from
/// other rig containers under [`Database::hostname`].
#[derive(Debug)]
pub struct Database {
    container: Container,
    kind: DatabaseKind,
    port: u16,
}

impl Database {
    /// Non-admin login.
    pub const USER: &'static str = "vyron";
    pub const PASSWORD: &'static str = "vyron-db-pw";
    /// Database owned by [`Self::USER`].
    pub const NAME: &'static str = "vyrondb";
    /// Password of the engine's admin (`root` on MySQL).
    pub const ADMIN_PASSWORD: &'static str = "root-db-pw";

    pub fn kind(&self) -> DatabaseKind {
        self.kind
    }

    /// Port published on the loopback address of the machine running the tests.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Host name other rig containers use.
    pub fn hostname(&self) -> &str {
        &self.container.alias
    }

    /// Port inside the rig network (the engine's standard port).
    pub fn internal_port(&self) -> u16 {
        match self.kind {
            DatabaseKind::MySql => 3306,
            DatabaseKind::Postgres => 5432,
        }
    }

    /// Runs a POSIX `sh` script inside the database container.
    pub fn exec(&self, script: &str) -> Result<ExecOutput, RigError> {
        self.container.exec(None, script)
    }
}

/// A file of an image, for servers that would fetch it from the internet.
pub fn file_of_image(image: &str, path: &str) -> Result<String, RigError> {
    ensure_pulled(image)?;
    docker::run(&[
        "run",
        "--rm",
        "--label",
        LABEL,
        "--entrypoint",
        "cat",
        image,
        path,
    ])
}

fn ensure_pulled(image: &str) -> Result<(), RigError> {
    if docker::run(&["image", "inspect", "--format", "{{.Id}}", image]).is_err() {
        docker::run(&["pull", "--quiet", image])?;
    }
    Ok(())
}

/// The stock images do not stop when standard input closes, so wrap their
/// entrypoint with the same keep-alive the rig's own images use.
fn keepalive_command(server: &str) -> Vec<String> {
    vec![
        "-c".to_owned(),
        format!("docker-entrypoint.sh {server} & pid=$!; cat >/dev/null; kill $pid; wait $pid"),
    ]
}

/// Starts a fresh MySQL server.
pub fn mysql() -> Result<Database, RigError> {
    prepare()?;
    let image = "mysql:8.4";
    ensure_pulled(image)?;
    let options: Vec<String> = [
        "-p",
        "127.0.0.1::3306",
        // In memory, or preparing it waits for the disk of this computer.
        "--tmpfs",
        "/var/lib/mysql",
        "--entrypoint",
        "sh",
        "-e",
        &format!("MYSQL_ROOT_PASSWORD={}", Database::ADMIN_PASSWORD),
        "-e",
        &format!("MYSQL_DATABASE={}", Database::NAME),
        "-e",
        &format!("MYSQL_USER={}", Database::USER),
        "-e",
        &format!("MYSQL_PASSWORD={}", Database::PASSWORD),
    ]
    .iter()
    .map(|part| (*part).to_owned())
    .collect();
    let container = Container::start("mysql", image, &options, &keepalive_command("mysqld"))?;
    let port = container.host_port(3306)?;
    let probe = format!(
        "MYSQL_PWD={} mysqladmin ping --protocol=tcp -h 127.0.0.1 -u {} --silent",
        sh_quote(Database::PASSWORD),
        Database::USER
    );
    container.wait_until("MySQL", START_TIMEOUT, || {
        container
            .exec(None, &probe)
            .is_ok_and(|output| output.success())
    })?;
    Ok(Database {
        container,
        kind: DatabaseKind::MySql,
        port,
    })
}

/// Starts a fresh PostgreSQL server.
pub fn postgres() -> Result<Database, RigError> {
    prepare()?;
    let image = "postgres:18-alpine";
    ensure_pulled(image)?;
    let options: Vec<String> = [
        "-p",
        "127.0.0.1::5432",
        "--tmpfs",
        "/var/lib/postgresql",
        "--entrypoint",
        "sh",
        "-e",
        &format!("POSTGRES_PASSWORD={}", Database::PASSWORD),
        "-e",
        &format!("POSTGRES_USER={}", Database::USER),
        "-e",
        &format!("POSTGRES_DB={}", Database::NAME),
    ]
    .iter()
    .map(|part| (*part).to_owned())
    .collect();
    let container = Container::start("postgres", image, &options, &keepalive_command("postgres"))?;
    let port = container.host_port(5432)?;
    let probe = format!(
        "pg_isready -q -h 127.0.0.1 -U {} -d {}",
        Database::USER,
        Database::NAME
    );
    container.wait_until("PostgreSQL", START_TIMEOUT, || {
        container
            .exec(None, &probe)
            .is_ok_and(|output| output.success())
    })?;
    Ok(Database {
        container,
        kind: DatabaseKind::Postgres,
        port,
    })
}
