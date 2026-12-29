//! Proves that the test rig itself works, so that a failing feature test can
//! be trusted to mean a broken feature and not a broken rig.
//!
//! Every test here starts its own containers. They need Docker; without it
//! they print a SKIPPED notice (or fail when `VYRON_REQUIRE_RIG=1`).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a panic is the right way for a test helper to fail"
)]

use std::io::Read as _;
use std::net::TcpStream;
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant};

use vyron_testkit::{Database, DatabaseKind, Flavor, KeyKind, accounts, git_accounts, require_rig};

/// Runs `docker <args>` on the machine running the tests and returns standard output.
fn docker(args: &[&str]) -> String {
    let output = Command::new("docker").args(args).output().unwrap();
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

fn container_exists(name: &str) -> bool {
    docker(&[
        "ps",
        "-a",
        "--filter",
        &format!("name=^{name}$"),
        "--format",
        "{{.Names}}",
    ]) == name
}

fn wait_until_gone(name: &str, limit: Duration) -> bool {
    let deadline = Instant::now() + limit;
    while container_exists(name) {
        if Instant::now() > deadline {
            return false;
        }
        sleep(Duration::from_millis(200));
    }
    true
}

#[test]
fn debian_server_has_the_accounts_and_tools_the_tests_rely_on() {
    require_rig!();
    let server = vyron_testkit::debian().unwrap();
    assert_eq!(server.flavor(), Flavor::Debian);
    assert_eq!(server.host(), "127.0.0.1");

    // The SSH banner is served on the published loopback port.
    let mut stream = TcpStream::connect((server.host(), server.port())).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut banner = [0_u8; 8];
    stream.read_exact(&mut banner).unwrap();
    assert_eq!(&banner, b"SSH-2.0-");

    // Tools the brief asks for, plus those later milestones use.
    let missing = server
        .exec_root(
            "for tool in sshd sudo git ps ss tar zip unzip rsync curl rg bash docker puttygen \
             crontab; do command -v \"$tool\" >/dev/null 2>&1 || echo \"$tool\"; done",
        )
        .unwrap();
    assert_eq!(
        missing.stdout.trim(),
        "",
        "tools missing on the Debian server"
    );

    // Three kinds of sudo.
    let deploy = accounts::DEPLOY.name;
    let vyron = accounts::VYRON.name;
    let plain = accounts::PLAIN.name;
    assert!(server.exec_as(deploy, "sudo -n true").unwrap().success());
    assert!(!server.exec_as(vyron, "sudo -n true").unwrap().success());
    let with_password = format!(
        "printf '%s\\n' '{}' | sudo -S -p '' id -u",
        accounts::VYRON.password
    );
    assert_eq!(
        server.exec_as(vyron, &with_password).unwrap().stdout.trim(),
        "0"
    );
    let plain_try = format!(
        "printf '%s\\n' '{}' | sudo -S -p '' id -u",
        accounts::PLAIN.password
    );
    assert!(!server.exec_as(plain, &plain_try).unwrap().success());

    // The version-manager-style tool is invisible to a plain shell and visible
    // to a login + interactive shell. Project commands depend on this.
    assert!(
        !server
            .exec_as(vyron, "command -v vmtool")
            .unwrap()
            .success()
    );
    assert!(
        !server
            .exec_as(vyron, "bash -lc 'command -v vmtool'")
            .unwrap()
            .success()
    );
    let interactive = server
        .exec_as(vyron, "bash -lic 'vmtool' 2>/dev/null")
        .unwrap();
    assert_eq!(interactive.stdout.trim(), "vmtool 1.2.3");
}

#[test]
fn alpine_server_runs_busybox_without_bash() {
    require_rig!();
    let server = vyron_testkit::alpine().unwrap();
    assert_eq!(server.flavor(), Flavor::Alpine);

    let facts = server
        .exec_root(
            "command -v bash >/dev/null 2>&1 && echo has-bash; \
             command -v systemctl >/dev/null 2>&1 && echo has-systemd; \
             readlink -f \"$(command -v ps)\"; \
             for user in vyron deploy plain; do id -un \"$user\"; done; \
             command -v git sudo tar >/dev/null 2>&1 && echo tools-ok",
        )
        .unwrap();
    let lines: Vec<&str> = facts.stdout.lines().collect();
    assert!(
        !lines.contains(&"has-bash"),
        "Alpine must stay without bash"
    );
    assert!(
        !lines.contains(&"has-systemd"),
        "Alpine must stay without systemd"
    );
    assert!(
        lines.iter().any(|line| line.ends_with("busybox")),
        "ps should be BusyBox: {lines:?}"
    );
    for user in ["vyron", "deploy", "plain"] {
        assert!(lines.contains(&user), "user {user} missing: {lines:?}");
    }
    assert!(lines.contains(&"tools-ok"));

    // GNU-only options really are missing here, which is what makes this server useful.
    assert!(
        !server
            .exec_root("ps -eo pid,etimes >/dev/null 2>&1")
            .unwrap()
            .success()
    );
    assert!(
        server
            .exec_root("ps -o pid,comm >/dev/null 2>&1")
            .unwrap()
            .success()
    );

    assert!(
        server
            .exec_as(accounts::DEPLOY.name, "sudo -n true")
            .unwrap()
            .success()
    );
    assert!(
        !server
            .exec_as(accounts::VYRON.name, "sudo -n true")
            .unwrap()
            .success()
    );
}

#[test]
fn generated_keys_are_authorised_for_the_user() {
    require_rig!();
    let debian = vyron_testkit::debian().unwrap();

    let plain = debian
        .generate_key(accounts::VYRON.name, KeyKind::Ed25519, None)
        .unwrap();
    assert!(plain.public_line.starts_with("ssh-ed25519 "));
    assert!(
        plain
            .private_openssh
            .starts_with("-----BEGIN OPENSSH PRIVATE KEY-----")
    );
    assert!(
        plain
            .private_openssh
            .trim_end()
            .ends_with("-----END OPENSSH PRIVATE KEY-----")
    );
    let ppk = plain.private_ppk.unwrap();
    assert!(
        ppk.starts_with("PuTTY-User-Key-File-"),
        "unexpected PuTTY key: {ppk:.40}"
    );
    assert!(ppk.contains("Encryption: none"));

    let locked = debian
        .generate_key(accounts::VYRON.name, KeyKind::Rsa, Some("key pass'phrase"))
        .unwrap();
    assert!(locked.public_line.starts_with("ssh-rsa "));
    let locked_ppk = locked.private_ppk.unwrap();
    assert!(
        !locked_ppk.contains("Encryption: none"),
        "the PuTTY key should be encrypted"
    );

    let authorised = debian
        .exec_as(
            accounts::VYRON.name,
            "cat ~/.ssh/authorized_keys; stat -c '%a' ~/.ssh ~/.ssh/authorized_keys",
        )
        .unwrap()
        .stdout;
    assert!(authorised.contains(&plain.public_line));
    assert!(authorised.contains(&locked.public_line));
    assert!(
        authorised.trim_end().ends_with("700\n600"),
        "wrong modes: {authorised}"
    );

    // The passphrase really protects the key: the server-side tool refuses a wrong one.
    let check = |passphrase: &str| {
        let script = format!(
            "umask 077; file=$(mktemp); cat > \"$file\" <<'KEY'\n{}KEY\n\
             ssh-keygen -y -P '{passphrase}' -f \"$file\" >/dev/null 2>&1; code=$?; rm -f \"$file\"; exit $code",
            locked.private_openssh
        );
        debian.exec_root(&script).unwrap().success()
    };
    assert!(check("key pass'\\''phrase"));
    assert!(!check("wrong"));

    let alpine = vyron_testkit::alpine().unwrap();
    let ecdsa = alpine
        .generate_key(accounts::DEPLOY.name, KeyKind::Ecdsa, None)
        .unwrap();
    assert!(ecdsa.public_line.starts_with("ecdsa-sha2-nistp256 "));
    assert!(
        ecdsa.private_ppk.is_none(),
        "the Alpine server has no PuTTY tools"
    );
}

#[test]
fn host_keys_can_be_replaced_and_the_daemon_restarted() {
    require_rig!();
    let server = vyron_testkit::debian().unwrap();
    let before = server.host_key_fingerprints().unwrap();
    assert!(!before.is_empty());
    assert!(
        before
            .iter()
            .all(|fingerprint| fingerprint.starts_with("SHA256:"))
    );

    server.stop_sshd().unwrap();
    assert!(
        TcpStream::connect((server.host(), server.port()))
            .and_then(|mut stream| {
                stream.set_read_timeout(Some(Duration::from_secs(2)))?;
                let mut banner = [0_u8; 4];
                stream.read_exact(&mut banner)
            })
            .is_err(),
        "no banner may be served while the daemon is stopped"
    );
    server.start_sshd().unwrap();
    assert_eq!(server.host_key_fingerprints().unwrap(), before);

    server.rotate_host_keys().unwrap();
    let after = server.host_key_fingerprints().unwrap();
    assert_eq!(after.len(), before.len());
    assert!(
        after
            .iter()
            .all(|fingerprint| !before.contains(fingerprint))
    );
}

#[test]
fn git_server_gives_each_account_only_its_own_repositories() {
    require_rig!();
    let git = vyron_testkit::git_http().unwrap();
    let server = vyron_testkit::debian().unwrap();
    git.trust_on(&server).unwrap();

    let alice = git_accounts::ALICE;
    let bob = git_accounts::BOB;
    let status = |repo: &str, login: Option<(&str, &str)>| -> String {
        let user = login.map_or(String::new(), |(name, token)| {
            format!("-u '{name}:{token}'")
        });
        let script = format!(
            "curl -s -o /dev/null -w '%{{http_code}}' {user} '{}/info/refs?service=git-upload-pack'",
            git.https_url(repo)
        );
        server
            .exec_as(accounts::DEPLOY.name, &script)
            .unwrap()
            .stdout
            .trim()
            .to_owned()
    };

    assert_eq!(status("public", None), "200");
    assert_eq!(status("alpha", None), "401");
    assert_eq!(status("alpha", Some((alice.username, alice.token))), "200");
    assert_eq!(status("alpha", Some((bob.username, bob.token))), "401");
    assert_eq!(status("beta", Some((bob.username, bob.token))), "200");
    assert_eq!(status("beta", Some((alice.username, alice.token))), "401");
    assert_eq!(status("shared", Some((alice.username, alice.token))), "200");
    assert_eq!(status("shared", Some((bob.username, bob.token))), "200");
    assert_eq!(
        status("shared", Some((alice.username, "wrong-token"))),
        "401"
    );

    // A real clone through the trusted certificate, then a new commit made on
    // the server side is visible to a fetch.
    let clone = format!(
        "set -eu; cd ~; git clone -q {} public; git -C public rev-parse HEAD; \
         git -C public tag -l; git -C public branch -r",
        git.https_url("public")
    );
    let cloned = server
        .exec_as(accounts::DEPLOY.name, &clone)
        .unwrap()
        .into_stdout()
        .unwrap();
    let head = cloned.lines().next().unwrap().to_owned();
    assert_eq!(head, git.rev_parse("public", "main").unwrap());
    assert!(cloned.contains("v1.0.0"));
    assert!(cloned.contains("origin/feature/login"));

    let added = git
        .add_commit("public", "main", "note.txt", "hello", "docs: add a note")
        .unwrap();
    assert_ne!(added, head);
    let fetched = server
        .exec_as(
            accounts::DEPLOY.name,
            "git -C ~/public pull -q --ff-only && git -C ~/public rev-parse HEAD",
        )
        .unwrap()
        .into_stdout()
        .unwrap();
    assert_eq!(fetched.trim(), added);

    assert!(git.ssh_form_url("alpha").starts_with("git@"));
    assert!(
        git.ca_certificate()
            .unwrap()
            .starts_with("-----BEGIN CERTIFICATE-----")
    );
}

#[test]
fn mysql_accepts_the_test_login() {
    require_rig!();
    let database = vyron_testkit::mysql().unwrap();
    assert_eq!(database.kind(), DatabaseKind::MySql);
    assert_eq!(database.internal_port(), 3306);
    let query = format!(
        "MYSQL_PWD='{}' mysql --protocol=tcp -h 127.0.0.1 -u {} -N -e 'SELECT DATABASE()' {}",
        Database::PASSWORD,
        Database::USER,
        Database::NAME
    );
    assert_eq!(
        database.exec(&query).unwrap().into_stdout().unwrap().trim(),
        Database::NAME
    );
    assert!(TcpStream::connect(("127.0.0.1", database.port())).is_ok());
}

#[test]
fn postgres_accepts_the_test_login() {
    require_rig!();
    let database = vyron_testkit::postgres().unwrap();
    assert_eq!(database.kind(), DatabaseKind::Postgres);
    assert_eq!(database.internal_port(), 5432);
    let query = format!(
        "PGPASSWORD='{}' psql -h 127.0.0.1 -U {} -d {} -Atc 'SELECT current_database()'",
        Database::PASSWORD,
        Database::USER,
        Database::NAME
    );
    assert_eq!(
        database.exec(&query).unwrap().into_stdout().unwrap().trim(),
        Database::NAME
    );
    assert!(TcpStream::connect(("127.0.0.1", database.port())).is_ok());
}

#[test]
fn containers_are_labelled_and_removed_when_dropped() {
    require_rig!();
    let server = vyron_testkit::alpine().unwrap();
    let name = server.container_name().to_owned();
    assert!(name.starts_with("vyron-test-"));
    assert_eq!(
        docker(&[
            "inspect",
            "--format",
            "{{index .Config.Labels \"vyron-test\"}}",
            &name
        ]),
        "1"
    );
    assert_eq!(
        docker(&[
            "inspect",
            "--format",
            "{{index .Config.Labels \"vyron-test.pid\"}}",
            &name
        ]),
        std::process::id().to_string()
    );
    // Published on the loopback address only.
    let ports = docker(&["port", &name]);
    assert!(!ports.is_empty());
    assert!(
        ports.lines().all(|line| line.contains("-> 127.0.0.1:")),
        "not loopback-only: {ports}"
    );

    drop(server);
    assert!(
        wait_until_gone(&name, Duration::from_secs(20)),
        "{name} was not removed on drop"
    );
}

/// Environment variable that turns this test binary into the "crashing owner"
/// used by the next test.
const CRASH_HELPER: &str = "VYRON_RIG_SMOKE_CRASH_HELPER";

#[test]
fn containers_are_removed_when_their_owner_dies_without_cleaning_up() {
    require_rig!();

    if std::env::var_os(CRASH_HELPER).is_some() {
        // Child role: start a server, report its name, then die at once
        // without running any destructor.
        let server = vyron_testkit::alpine().unwrap();
        println!("RIG-CONTAINER={}", server.container_name());
        std::process::abort();
    }

    let output = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "containers_are_removed_when_their_owner_dies_without_cleaning_up",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CRASH_HELPER, "1")
        .output()
        .unwrap();
    assert!(!output.status.success(), "the helper should have aborted");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let name = stdout
        .lines()
        .find_map(|line| {
            line.split_once("RIG-CONTAINER=")
                .map(|(_, name)| name.trim())
        })
        .unwrap_or_else(|| panic!("the helper did not report a container: {stdout}"))
        .to_owned();

    assert!(
        wait_until_gone(&name, Duration::from_secs(30)),
        "{name} outlived the process that started it"
    );
}
