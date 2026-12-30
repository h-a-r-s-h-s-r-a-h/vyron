//! Measures the budgets of `docs/PERFORMANCE.md`. They need a quiet computer, so they only run
//! when asked for, one after another and in a release build:
//!
//! `cargo test --release -p vyron-core --test performance -- --ignored --nocapture --test-threads 1`
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests")]

mod common;

use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use common::App;
use serde_json::{Value, json};
use vyron_core::core::StreamMessage;
use vyron_testkit::{KeyKind, SshServer, accounts, alpine, debian, require_rig};

fn milliseconds(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

/// How often the interface asks, unless it is changed in Settings.
#[cfg(target_os = "linux")]
const EVERY: Duration = Duration::from_secs(2);

/// The middle and the 95th of a hundred.
fn spread(mut times: Vec<Duration>) -> (f64, f64) {
    times.sort();
    (
        milliseconds(times[times.len() / 2]),
        milliseconds(times[times.len() * 95 / 100]),
    )
}

/// The programs of this computer, to compare with. The app itself never uses them.
struct Native {
    folder: tempfile::TempDir,
    port: u16,
    target: String,
}

impl Native {
    fn new(server: &SshServer) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let key = server
            .generate_key(accounts::DEPLOY.name, KeyKind::Ed25519, None)
            .unwrap();
        let file = folder.path().join("key");
        std::fs::write(&file, key.private_openssh).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
        }
        Self {
            folder,
            port: server.port(),
            target: format!("{}@{}", accounts::DEPLOY.name, server.host()),
        }
    }

    fn command(&self, program: &str, port: &str) -> Command {
        let mut command = Command::new(program);
        command
            .args(["-F", "none", "-i"])
            .arg(self.folder.path().join("key"))
            .args([port, &self.port.to_string()])
            .args(["-o", "StrictHostKeyChecking=no", "-o", "LogLevel=ERROR"])
            .args([
                "-o",
                "UserKnownHostsFile=/dev/null",
                "-o",
                "IdentitiesOnly=yes",
            ]);
        command
    }

    fn copy(&self, from: &str, to: &str) -> Duration {
        let started = Instant::now();
        let status = self.command("scp", "-P").args(["-q", from, to]).status();
        assert!(status.unwrap().success());
        started.elapsed()
    }
}

async fn transfer(app: &App, server: &str, request: Value) -> Duration {
    let started = Instant::now();
    let id = app.ok(server, "transfers", request).await;
    loop {
        let all = app.app(json!({ "do": "transfers" })).await.unwrap();
        let view = all.as_array().unwrap().iter().find(|view| view["id"] == id);
        match view.unwrap()["state"].as_str().unwrap() {
            "waiting" | "running" => tokio::time::sleep(Duration::from_millis(5)).await,
            "done" => return started.elapsed(),
            _ => panic!("{view:?}"),
        }
    }
}

fn file_of(folder: &Path, name: &str, megabytes: usize) -> PathBuf {
    let path = folder.join(name);
    let mut file = std::fs::File::create(&path).unwrap();
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let mut part = Vec::with_capacity(1_000_000);
    for _ in 0..megabytes {
        part.clear();
        while part.len() < 1_000_000 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            part.extend(state.to_le_bytes());
        }
        file.write_all(&part).unwrap();
    }
    path
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "measures time"]
async fn throughput_against_scp() {
    require_rig!();
    let server = debian().unwrap();
    let app = App::new();
    let id = app.open(&server, accounts::DEPLOY).await;
    let native = Native::new(&server);
    let here = tempfile::tempdir().unwrap();
    let big = file_of(here.path(), "big.bin", 200);
    let (mut up, mut down) = (Vec::new(), Vec::new());
    // In turns, so that a busy moment meets both.
    for round in 0..5 {
        let theirs = native.copy(
            big.to_str().unwrap(),
            &format!("{}:/home/deploy/theirs.bin", native.target),
        );
        let folder = format!("/home/deploy/{round}");
        server
            .exec_as(accounts::DEPLOY.name, &format!("mkdir {folder}"))
            .unwrap();
        let request = json!({ "do": "upload", "files": [big], "to": folder, "verify": false });
        up.push((transfer(&app, &id, request).await, theirs));

        let theirs = native.copy(
            &format!("{}:/home/deploy/theirs.bin", native.target),
            here.path().join("theirs.bin").to_str().unwrap(),
        );
        let to = here.path().join(round.to_string());
        std::fs::create_dir(&to).unwrap();
        let request = json!({ "do": "download", "paths": [format!("{folder}/big.bin")], "to": to.join("big.bin"), "verify": false });
        down.push((transfer(&app, &id, request).await, theirs));
        std::fs::remove_dir_all(&to).unwrap();
    }
    for (what, times) in [("upload", up), ("download", down)] {
        let (ours, theirs): (Vec<_>, Vec<_>) = times.into_iter().unzip();
        let speed = |times| 200_000.0 / spread(times).0;
        let (ours, theirs) = (speed(ours), speed(theirs));
        println!(
            "{what}: {ours:.0} MB/s, scp {theirs:.0} MB/s, {:.0}%",
            ours / theirs * 100.0
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "measures time"]
async fn a_folder_of_a_thousand() {
    require_rig!();
    for server in [debian().unwrap(), alpine().unwrap()] {
        let app = App::new();
        let id = app.open(&server, accounts::DEPLOY).await;
        server
            .exec_as(
                accounts::DEPLOY.name,
                "mkdir ~/many && cd ~/many && for n in $(seq 1000); do : > \"file $n.txt\"; done",
            )
            .unwrap();
        let mut times = Vec::new();
        for _ in 0..40 {
            let started = Instant::now();
            let request = json!({ "do": "list", "path": "/home/deploy/many" });
            app.ok(&id, "files", request).await;
            times.push(started.elapsed());
        }
        let first = milliseconds(times[0]);
        let (middle, high) = spread(times);
        println!(
            "folder of 1,000 on {:?}: first {first:.1} ms, middle {middle:.1} ms, 95% {high:.1} ms",
            server.flavor()
        );
    }
}

/// Types letters one by one and waits for each to come back.
fn echo(mut send: impl FnMut(u8), back: &mpsc::Receiver<Vec<u8>>) -> (f64, f64) {
    while back.recv_timeout(Duration::from_secs(1)).is_ok() {}
    let mut times = Vec::new();
    for letter in (b'a'..=b'z').cycle().take(300) {
        let started = Instant::now();
        send(letter);
        while !back
            .recv_timeout(Duration::from_secs(5))
            .unwrap()
            .contains(&letter)
        {}
        times.push(started.elapsed());
        std::thread::sleep(Duration::from_millis(5));
    }
    spread(times)
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "measures time"]
async fn a_keystroke_against_ssh() {
    require_rig!();
    let server = debian().unwrap();
    let app = App::new();
    let id = app.open(&server, accounts::DEPLOY).await;
    let native = Native::new(&server);

    let (send, back) = mpsc::channel();
    let request = json!({ "kind": "terminal", "columns": 400, "rows": 24 });
    let stream = app
        .core
        .open_stream(&id, request, move |message| {
            if let StreamMessage::Output(bytes) = message {
                let _ = send.send(bytes);
            }
        })
        .unwrap();
    let core = app.core.clone();
    let ours = tokio::task::spawn_blocking(move || {
        echo(|key| core.stream_input(stream, vec![key]).unwrap(), &back)
    })
    .await
    .unwrap();

    let mut child = native
        .command("ssh", "-p")
        .args(["-tt", &native.target])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = child.stdout.take().unwrap();
    let (send, back) = mpsc::channel();
    std::thread::spawn(move || {
        let mut buffer = [0; 4096];
        while let Ok(read) = output.read(&mut buffer)
            && read > 0
            && send.send(buffer[..read].to_vec()).is_ok()
        {}
    });
    let theirs = tokio::task::spawn_blocking(move || {
        echo(
            |key| {
                input.write_all(&[key]).unwrap();
                input.flush().unwrap();
            },
            &back,
        )
    })
    .await
    .unwrap();
    child.kill().unwrap();
    child.wait().unwrap();
    println!(
        "keystroke: {:.2} ms (95% {:.2} ms), ssh {:.2} ms (95% {:.2} ms)",
        ours.0, ours.1, theirs.0, theirs.1
    );
}

#[cfg(target_os = "linux")]
fn used(server: &SshServer) -> f64 {
    let script = "awk '/^usage_usec/ { print $2 }' /sys/fs/cgroup/cpu.stat";
    let out = server.exec_root(script).unwrap().into_stdout().unwrap();
    out.trim().parse::<f64>().unwrap() / 1_000_000.0
}

#[cfg(target_os = "linux")]
fn memory(name: &str) -> f64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let line = status.lines().find(|line| line.starts_with(name)).unwrap();
    let kilobytes: f64 = line.split_whitespace().nth(1).unwrap().parse().unwrap();
    kilobytes / 1024.0
}

#[cfg(target_os = "linux")]
#[tokio::test(flavor = "multi_thread")]
#[ignore = "measures time"]
async fn three_servers_that_are_only_watched() {
    const TIME: Duration = Duration::from_secs(30);
    require_rig!();
    let servers = [debian().unwrap(), alpine().unwrap(), debian().unwrap()];
    let app = App::new();
    let mut ids = Vec::new();
    for server in &servers {
        ids.push(app.open(server, accounts::DEPLOY).await);
    }
    tokio::time::sleep(Duration::from_secs(5)).await;
    println!(
        "core with 3 servers: {:.1} MB, of which {:.1} MB its own",
        memory("VmRSS"),
        memory("RssAnon")
    );
    // What reading the counter costs, and what the server does by itself.
    let mut idle = Vec::new();
    for server in &servers {
        idle.push(used(server));
    }
    tokio::time::sleep(TIME).await;
    for (server, idle) in servers.iter().zip(&mut idle) {
        *idle = used(server) - *idle;
    }
    let mut busy: Vec<f64> = servers.iter().map(used).collect();
    let started = Instant::now();
    let mut ticks = 0;
    while started.elapsed() < TIME {
        for id in &ids {
            app.ok(id, "metrics", json!({ "do": "sample" })).await;
        }
        ticks += 1;
        tokio::time::sleep_until((started + EVERY * ticks).into()).await;
    }
    let time = started.elapsed().as_secs_f64();
    for ((server, busy), idle) in servers.iter().zip(&mut busy).zip(&idle) {
        *busy = used(server) - *busy;
        println!(
            "metrics on {:?}: {:.2}% of one core, of which {:.2}% also without them",
            server.flavor(),
            *busy / time * 100.0,
            idle / TIME.as_secs_f64() * 100.0
        );
    }
}
