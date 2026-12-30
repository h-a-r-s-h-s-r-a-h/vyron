//! What a server is and which tools it has. Asked once per connection.

use std::collections::BTreeSet;

use serde::Serialize;

use super::Script;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Probe {
    /// `Linux`, or another name; panels that need `/proc` are hidden then.
    pub system: String,
    pub kernel: String,
    pub arch: String,
    /// `Debian GNU/Linux 13 (trixie)`
    pub os: String,
    /// `debian`, `alpine`, `almalinux` …
    pub os_id: String,
    pub hostname: String,
    pub cpus: u32,
    pub cpu_model: String,
    pub user: String,
    pub uid: u32,
    pub home: String,
    pub shell: String,
    /// Tools that exist, and features written like tools (`docker-compose-plugin`, `systemd`).
    pub tools: BTreeSet<String>,
    /// The Docker daemon answers without `sudo`.
    pub docker_direct: bool,
    pub sudo_passwordless: bool,
}

impl Probe {
    #[must_use]
    pub fn has(&self, tool: &str) -> bool {
        self.tools.contains(tool)
    }

    #[must_use]
    pub fn is_linux(&self) -> bool {
        self.system == "Linux"
    }

    pub(crate) fn script() -> Script {
        Script::new(
            r#"PATH="$PATH:/usr/local/sbin:/usr/sbin:/sbin"
say() { printf '%s=%s\n' "$1" "$2"; }
say system "$(uname -s)"
say kernel "$(uname -r)"
say arch "$(uname -m)"
if [ -r /etc/os-release ]; then ( . /etc/os-release; say os "$PRETTY_NAME"; say os_id "$ID" ); fi
say hostname "$(hostname 2>/dev/null || cat /etc/hostname 2>/dev/null)"
say cpus "$(nproc 2>/dev/null || grep -c '^processor' /proc/cpuinfo 2>/dev/null)"
say cpu_model "$(sed -n 's/^model name[^:]*: *//p' /proc/cpuinfo 2>/dev/null | head -n 1)"
say user "$(id -un)"
say uid "$(id -u)"
say home "$HOME"
say shell "$SHELL"
for t in git docker podman systemctl journalctl nginx apache2 httpd caddy php certbot ufw firewall-cmd \
  crontab ss netstat rg tar gzip zip unzip mysql mariadb psql mysqldump mariadb-dump pg_dump redis-cli \
  mongosh curl wget rsync tmux screen bash sudo rc-service service supervisorctl fail2ban-client sshd openssl \
  sha256sum lsblk traceroute dig nslookup getent apt-get dnf yum apk timedatectl hostnamectl nc ping \
  sqlite3 setfacl aa-status getenforce; do
  command -v "$t" >/dev/null 2>&1 && say tool "$t"
done
[ -d /run/systemd/system ] && say tool systemd
if command -v docker >/dev/null 2>&1; then
  docker compose version >/dev/null 2>&1 && say tool docker-compose-plugin
  docker version >/dev/null 2>&1 && say docker_direct yes
fi
if command -v bash >/dev/null 2>&1; then found=$(bash -lic 'command -v pm2' 2>/dev/null </dev/null)
else found=$(command -v pm2 2>/dev/null); fi
[ -n "$found" ] && say tool pm2
sudo -n true >/dev/null 2>&1 && say sudo_passwordless yes
true"#,
        )
    }

    pub(crate) fn parse(text: &str) -> Self {
        let mut probe = Self::default();
        for (name, value) in text.lines().filter_map(|line| line.split_once('=')) {
            let value = value.trim().to_owned();
            match name {
                "system" => probe.system = value,
                "kernel" => probe.kernel = value,
                "arch" => probe.arch = value,
                "os" => probe.os = value,
                "os_id" => probe.os_id = value,
                "hostname" => probe.hostname = value,
                "cpus" => probe.cpus = value.parse().unwrap_or(0),
                "cpu_model" => probe.cpu_model = value,
                "user" => probe.user = value,
                "uid" => probe.uid = value.parse().unwrap_or(u32::MAX),
                "home" => probe.home = value,
                "shell" => probe.shell = value,
                "tool" => {
                    probe.tools.insert(value);
                }
                "docker_direct" => probe.docker_direct = true,
                "sudo_passwordless" => probe.sudo_passwordless = true,
                _ => {}
            }
        }
        probe
    }
}
