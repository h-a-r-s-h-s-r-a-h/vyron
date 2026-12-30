//! Uploads and downloads against real servers. The servers of the test rig need Linux, and the
//! folders that are sent have links and rights of Unix.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests")]

mod common;

use std::path::Path;
use std::time::{Duration, Instant};

use common::{App, code};
use serde_json::{Value, json};
use vyron_core::core::Event;
use vyron_testkit::{Flavor, SshServer, accounts, alpine, available_or_explain, debian};

const HOME: &str = "/home/deploy";

fn noise(size: usize) -> Vec<u8> {
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let mut bytes = Vec::with_capacity(size + 8);
    while bytes.len() < size {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        bytes.extend_from_slice(&state.to_le_bytes());
    }
    bytes.truncate(size);
    bytes
}

async fn view(app: &App, id: &Value) -> Value {
    let all = app.app(json!({ "do": "transfers" })).await.unwrap();
    let all = all.as_array().unwrap();
    all.iter().find(|view| view["id"] == *id).unwrap().clone()
}

/// Waits until a transfer is over, answering conflicts with `choices` one after another.
async fn finish(app: &App, id: &Value, choices: &[(&str, bool)]) -> Value {
    let until = Instant::now() + Duration::from_secs(300);
    let mut answered = 0;
    loop {
        let conflicts: Vec<u64> = app
            .events
            .lock()
            .unwrap()
            .iter()
            .filter_map(|event| match event {
                Event::Conflict { conflict } => Some(conflict.id),
                _ => None,
            })
            .collect();
        if let Some(conflict) = conflicts.get(answered) {
            let (choice, all) = choices[answered];
            answered += 1;
            app.app(json!({ "do": "resolve", "id": conflict, "choice": choice, "all": all }))
                .await
                .unwrap();
        }
        let view = view(app, id).await;
        if !matches!(view["state"].as_str().unwrap(), "waiting" | "running") {
            assert_eq!(answered, choices.len());
            app.events.lock().unwrap().clear();
            return view;
        }
        assert!(Instant::now() < until, "{view}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

async fn run(app: &App, server: &str, request: Value, choices: &[(&str, bool)]) -> Value {
    let id = app.ok(server, "transfers", request).await;
    finish(app, &id, choices).await
}

fn sha(server: &SshServer, path: &str) -> String {
    let out = server
        .exec_root(&format!("sha256sum '{path}'"))
        .unwrap()
        .into_stdout()
        .unwrap();
    out[..64].to_owned()
}

fn local_sha(path: &Path) -> String {
    let out = std::process::Command::new("sha256sum")
        .arg(path)
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap()[..64].to_owned()
}

fn leftovers(server: &SshServer, folder: &str) -> String {
    server
        .exec_root(&format!("find '{folder}' -name '.vyron-*'"))
        .unwrap()
        .into_stdout()
        .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn one_file_there_and_back_with_checksums() {
    if !available_or_explain() {
        return;
    }
    for server in [debian().unwrap(), alpine().unwrap()] {
        let app = App::new();
        let id = app.open(&server, accounts::DEPLOY).await;
        let here = tempfile::tempdir().unwrap();
        let file = here.path().join("day's $(data).bin");
        std::fs::write(&file, noise(30_000_001)).unwrap();
        let request = json!({ "do": "upload", "files": [file], "to": HOME, "verify": true });
        let done = run(&app, &id, request, &[]).await;
        assert_eq!(
            (&done["state"], &done["verified"], &done["bytes"]),
            (&json!("done"), &json!("yes"), &json!(30_000_001)),
            "{done}"
        );
        let back = here.path().join("back.bin");
        let request = json!({ "do": "download", "paths": [format!("{HOME}/day's $(data).bin")], "to": back, "verify": true });
        let done = run(&app, &id, request, &[]).await;
        assert_eq!(
            (&done["state"], &done["verified"]),
            (&json!("done"), &json!("yes")),
            "{done}"
        );
        assert_eq!(local_sha(&file), local_sha(&back));
        assert_eq!(leftovers(&server, HOME), "");
        assert_eq!(std::fs::read_dir(here.path()).unwrap().count(), 2);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_with_many_files() {
    if !available_or_explain() {
        return;
    }
    let server = debian().unwrap();
    let app = App::new();
    let id = app.open(&server, accounts::DEPLOY).await;
    let here = tempfile::tempdir().unwrap();
    let site = here.path().join("site");
    for number in 0..2000 {
        let folder = site.join(format!("dir {}", number % 40));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join(format!("file {number}.txt"));
        std::fs::write(&file, format!("content {number}")).unwrap();
    }
    for left_out in ["node_modules/a", ".git"] {
        std::fs::create_dir_all(site.join(left_out)).unwrap();
        std::fs::write(site.join(left_out).join("x"), "x").unwrap();
    }
    std::os::unix::fs::symlink("dir 1", site.join("current")).unwrap();
    let script = site.join("run.sh");
    std::fs::write(&script, "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(&script, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();

    let upload = json!({ "do": "upload", "files": [site], "to": HOME });
    let done = run(&app, &id, upload.clone(), &[]).await;
    assert_eq!(
        (&done["state"], &done["files"], &done["skipped"]),
        (&json!("done"), &json!(2001), &json!(2)),
        "{done}"
    );
    let state = server.exec_as("deploy", "cd ~/site && find . -type f | wc -l; readlink current; stat -c %a run.sh; cat 'dir 7/file 1927.txt'").unwrap();
    assert_eq!(
        state.into_stdout().unwrap().trim(),
        "2001\ndir 1\n755\ncontent 1927"
    );
    let local = std::process::Command::new("sh").arg("-c").arg("cd \"$1\" && find . -type f ! -path '*/node_modules/*' ! -path './.git/*' | LC_ALL=C sort | tr '\\n' '\\0' | xargs -0 sha256sum | sha256sum").arg("sh").arg(&site).output().unwrap();
    let remote = server.exec_as("deploy", "cd ~/site && find . -type f | LC_ALL=C sort | tr '\\n' '\\0' | xargs -0 sha256sum | sha256sum").unwrap();
    assert_eq!(remote.into_stdout().unwrap().as_bytes(), local.stdout);

    // Again without anything left out, skipping all that is there.
    let mut all = upload;
    all["exclude"] = json!([]);
    let done = run(&app, &id, all, &[("skip", true)]).await;
    assert_eq!(
        (&done["state"], &done["files"]),
        (&json!("done"), &json!(2)),
        "{done}"
    );

    // Down as an archive, leaving the same out.
    let archive = here.path().join("site.tar.gz");
    let request = json!({ "do": "download", "paths": [format!("{HOME}/site")], "to": archive });
    let done = run(&app, &id, request, &[]).await;
    assert_eq!(
        (&done["state"], &done["skipped"]),
        (&json!("done"), &json!(2)),
        "{done}"
    );
    let list = std::process::Command::new("tar")
        .arg("-tzf")
        .arg(&archive)
        .output()
        .unwrap();
    let list = String::from_utf8(list.stdout).unwrap();
    assert_eq!(
        list.lines().filter(|line| line.ends_with(".txt")).count(),
        2000
    );
    assert!(!list.contains("node_modules") && !list.contains(".git"));
}

#[tokio::test(flavor = "multi_thread")]
async fn files_that_are_already_there() {
    if !available_or_explain() {
        return;
    }
    let server = debian().unwrap();
    let app = App::new();
    let id = app.open(&server, accounts::DEPLOY).await;
    let here = tempfile::tempdir().unwrap();
    let site = here.path().join("site");
    std::fs::create_dir(&site).unwrap();
    for name in ["a.txt", "b.txt", "c.txt"] {
        std::fs::write(site.join(name), "incoming").unwrap();
    }
    let reset = || {
        server.exec_as("deploy", "rm -rf ~/site; mkdir ~/site; cd ~/site; for f in a b c; do echo existing > $f.txt; chmod 604 $f.txt; done; touch -d '2001-01-01' a.txt c.txt; touch -d '2099-01-01' b.txt").unwrap();
    };
    let show = || {
        server
            .exec_as(
                "deploy",
                "cd ~/site && for f in *; do echo \"$f=$(cat \"$f\")\"; done | tr '\\n' ' '",
            )
            .unwrap()
            .into_stdout()
            .unwrap()
    };
    let upload = json!({ "do": "upload", "files": [site], "to": HOME });

    // Only the older ones, answered once for all.
    reset();
    let done = run(&app, &id, upload.clone(), &[("newer", true)]).await;
    assert_eq!((&done["files"], &done["skipped"]), (&json!(2), &json!(1)));
    assert_eq!(show(), "a.txt=incoming b.txt=existing c.txt=incoming ");
    let mode = server.exec_as("deploy", "stat -c %a ~/site/a.txt").unwrap();
    assert_eq!(
        mode.into_stdout().unwrap().trim(),
        "604",
        "a replaced file keeps its rights"
    );

    // One by one.
    reset();
    run(
        &app,
        &id,
        upload.clone(),
        &[("replace", false), ("skip", false), ("keep_both", false)],
    )
    .await;
    let after = show();
    assert_eq!(
        (
            after.matches("incoming").count(),
            after.matches("existing").count(),
            after.matches("(2)").count()
        ),
        (2, 2, 1),
        "{after}"
    );

    // Files of another owner keep that owner.
    server.exec_root("chown root /home/deploy/site/a.txt; chmod 666 /home/deploy/site/a.txt; echo existing > /home/deploy/site/a.txt").unwrap();
    let one =
        json!({ "do": "upload", "files": [site.join("a.txt")], "to": format!("{HOME}/site") });
    let done = run(&app, &id, one, &[("replace", false)]).await;
    assert_eq!(done["state"], "done", "{done}");
    let state = server
        .exec_root("cd /home/deploy/site; cat a.txt; stat -c ' %U %a' a.txt")
        .unwrap();
    assert_eq!(state.into_stdout().unwrap(), "incoming root 666\n");
    assert_eq!(leftovers(&server, HOME), "");
}

#[tokio::test(flavor = "multi_thread")]
async fn cancelling_leaves_nothing_and_retrying_finishes() {
    if !available_or_explain() {
        return;
    }
    let server = debian().unwrap();
    let app = App::new();
    let id = app.open(&server, accounts::DEPLOY).await;
    let here = tempfile::tempdir().unwrap();
    let file = here.path().join("big.bin");
    std::fs::write(&file, noise(200_000_000)).unwrap();
    let transfer = app
        .ok(
            &id,
            "transfers",
            json!({ "do": "upload", "files": [file], "to": HOME }),
        )
        .await;
    while view(&app, &transfer).await["bytes"].as_u64().unwrap() == 0 {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    app.app(json!({ "do": "cancel_transfer", "id": transfer }))
        .await
        .unwrap();
    assert_eq!(finish(&app, &transfer, &[]).await["state"], "cancelled");
    assert_eq!(
        server
            .exec_as("deploy", "ls -A ~ | grep -c -e big -e vyron")
            .unwrap()
            .into_stdout()
            .unwrap_or_default()
            .trim()
            .replace('0', ""),
        ""
    );
    app.ok(&id, "transfers", json!({ "do": "retry", "id": transfer }))
        .await;
    assert_eq!(finish(&app, &transfer, &[]).await["state"], "done");
    assert_eq!(sha(&server, "/home/deploy/big.bin"), local_sha(&file));

    // The same for a download: the chosen name appears only when the file is complete.
    let to = here.path().join("down.bin");
    let transfer = app
        .ok(
            &id,
            "transfers",
            json!({ "do": "download", "paths": ["/home/deploy/big.bin"], "to": to }),
        )
        .await;
    while view(&app, &transfer).await["bytes"].as_u64().unwrap() == 0 {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    app.app(json!({ "do": "cancel_transfer", "id": transfer }))
        .await
        .unwrap();
    assert_eq!(finish(&app, &transfer, &[]).await["state"], "cancelled");
    assert_eq!(std::fs::read_dir(here.path()).unwrap().count(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn root_folders_damaged_files_and_refusals() {
    if !available_or_explain() {
        return;
    }
    for server in [debian().unwrap(), alpine().unwrap()] {
        let app = App::new();
        let id = app.open(&server, accounts::DEPLOY).await;
        let here = tempfile::tempdir().unwrap();
        let file = here.path().join("app.conf");
        std::fs::write(&file, "x").unwrap();
        let mut upload = json!({ "do": "upload", "files": [file], "to": "/etc" });
        let failed = run(&app, &id, upload.clone(), &[]).await;
        assert_eq!(failed["error"]["code"], "permission_denied", "{failed}");
        upload["root"] = json!(true);
        assert_eq!(run(&app, &id, upload.clone(), &[]).await["state"], "done");
        assert!(server.exec_root("test -O /etc/app.conf").unwrap().success());

        // A checksum tool that lies stands for a file damaged on the way.
        server.exec_root("p=$(command -v sha256sum); mv $p $p.real; printf '#!/bin/sh\\ncat >/dev/null; echo 0000 -\\n' > $p; chmod 755 $p").unwrap();
        let request = json!({ "do": "upload", "files": [file], "to": HOME, "verify": true });
        let failed = run(&app, &id, request, &[]).await;
        assert_eq!(failed["state"], "failed", "{failed}");
        assert_eq!(
            server
                .exec_root("ls -A /home/deploy | grep -e app.conf -e vyron; true")
                .unwrap()
                .into_stdout()
                .unwrap(),
            ""
        );
        let _ = server.exec_root("p=$(command -v sha256sum); mv -f $p.real $p");

        // On a locked server nothing is uploaded, but downloads work.
        let locked = app
            .save(&server, accounts::DEPLOY, json!({ "read_only": true }))
            .await;
        app.connect(&locked).await;
        assert_eq!(
            code(app.on(&locked, "transfers", upload).await),
            "server_read_only"
        );
        let request =
            json!({ "do": "download", "paths": ["/etc/hostname"], "to": here.path().join("h") });
        assert_eq!(run(&app, &locked, request, &[]).await["state"], "done");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_server_fetches_an_address() {
    if !available_or_explain() {
        return;
    }
    for server in [debian().unwrap(), alpine().unwrap()] {
        let app = App::new();
        let id = app.open(&server, accounts::DEPLOY).await;
        // A web server of one file on the test server itself.
        server
            .exec_root("mkdir -p /tmp/www && head -c 100000 /dev/urandom > /tmp/www/data")
            .unwrap();
        let start = match server.flavor() {
            Flavor::Debian => {
                r#"perl -MIO::Socket::INET -e '$s = IO::Socket::INET->new(LocalAddr => "127.0.0.1", LocalPort => 8099, Listen => 5, ReuseAddr => 1);
                    open F, "/tmp/www/data"; binmode F; { local $/; $d = <F> }
                    while ($c = $s->accept) { while (<$c>) { last } print $c "HTTP/1.0 200 OK\r\nContent-Length: 100000\r\n\r\n$d"; close $c }' >/dev/null 2>&1 &"#
            }
            Flavor::Alpine | Flavor::Docker | Flavor::Databases | Flavor::Systemd => {
                r#"printf '#!/bin/sh\nread -r line\nprintf "HTTP/1.0 200 OK\\r\\nContent-Length: 100000\\r\\n\\r\\n"\ncat /tmp/www/data\nsleep 1\n' > /tmp/www/answer; chmod 755 /tmp/www/answer
                    nc -lk -s 127.0.0.1 -p 8099 -e /tmp/www/answer >/dev/null 2>&1 &"#
            }
        };
        server.exec_root(start).unwrap();
        let listening = "until grep -q ':1FA3 ' /proc/net/tcp; do sleep 0.05; done";
        server.exec_root(listening).unwrap();
        let fetch = |url: &str, name: &str| json!({ "do": "fetch", "url": url, "to": format!("{HOME}/{name}") });
        let done = run(
            &app,
            &id,
            fetch(
                "http://127.0.0.1:8099/data?x=$(touch${IFS}/tmp/hacked)",
                "data",
            ),
            &[],
        )
        .await;
        assert_eq!(done["state"], "done", "{done}");
        assert_eq!(
            sha(&server, "/home/deploy/data"),
            sha(&server, "/tmp/www/data")
        );
        assert!(!server.exec_root("test -e /tmp/hacked").unwrap().success());
        let failed = run(&app, &id, fetch("http://127.0.0.1:8099/data", "data"), &[]).await;
        assert_eq!(failed["error"]["code"], "exists");
        let failed = run(&app, &id, fetch("http://127.0.0.1:1/", "other"), &[]).await;
        assert_eq!(failed["state"], "failed");
        assert_eq!(leftovers(&server, HOME), "");
        assert_eq!(
            code(
                app.on(&id, "transfers", fetch("file:///etc/shadow", "s"))
                    .await
            ),
            "invalid_input"
        );
    }
}

/// Memory and speed with one gigabyte. Slow, so it runs only when asked for:
/// `cargo test -p vyron-core --release --test transfers -- --ignored --nocapture`.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "writes several gigabytes"]
async fn one_gigabyte_with_flat_memory() {
    let peak = || {
        let status = std::fs::read_to_string("/proc/self/status").unwrap();
        let line = status
            .lines()
            .find(|line| line.starts_with("VmHWM"))
            .unwrap();
        line.split_whitespace()
            .nth(1)
            .unwrap()
            .parse::<u64>()
            .unwrap()
            / 1024
    };
    let server = debian().unwrap();
    let app = App::new();
    let id = app.open(&server, accounts::DEPLOY).await;
    let here = tempfile::tempdir().unwrap();
    let file = here.path().join("big.bin");
    let status = std::process::Command::new("head")
        .args(["-c", "1073741824", "/dev/urandom"])
        .stdout(std::fs::File::create(&file).unwrap())
        .status()
        .unwrap();
    assert!(status.success());
    let before = peak();
    let started = Instant::now();
    assert_eq!(
        run(
            &app,
            &id,
            json!({ "do": "upload", "files": [file], "to": HOME }),
            &[]
        )
        .await["state"],
        "done"
    );
    let up = started.elapsed();
    let started = Instant::now();
    let back = here.path().join("back.bin");
    assert_eq!(
        run(
            &app,
            &id,
            json!({ "do": "download", "paths": [format!("{HOME}/big.bin")], "to": back }),
            &[]
        )
        .await["state"],
        "done"
    );
    let down = started.elapsed();
    let grown = peak() - before;
    println!("up {up:?}, down {down:?}, memory +{grown} MB");
    assert_eq!(local_sha(&file), local_sha(&back));
    assert_eq!(sha(&server, "/home/deploy/big.bin"), local_sha(&file));
    assert!(grown < 60, "{grown} MB");
}
