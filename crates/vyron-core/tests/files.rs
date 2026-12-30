//! File actions and the editor against real servers, with names that break careless scripts.
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests")]

mod common;

use common::{App, code};
use serde_json::{Value, json};
use vyron_testkit::{Flavor, SshServer, accounts, alpine, available_or_explain, debian};

const NAMES: [&str; 14] = [
    "plain.txt",
    "with space.txt",
    " leading",
    "trailing ",
    "-dash",
    "--help",
    "quote'single",
    "quote\"double",
    "$HOME `id` $(id)",
    "back\\slash",
    "new\nline",
    "ünï日本 🚀",
    "*?[x]",
    // A byte that is not valid text, as the interface sees it.
    "bad\u{ef98}byte",
];

async fn open(server: &SshServer) -> (App, String, String) {
    let app = App::new();
    let id = app.open(server, accounts::DEPLOY).await;
    let folder = app.ok(&id, "server", json!({ "do": "probe" })).await["home"].clone();
    (app, id, folder.as_str().unwrap().to_owned())
}

async fn names(app: &App, id: &str, folder: &str) -> Vec<String> {
    let list = app
        .ok(id, "files", json!({ "do": "list", "path": folder }))
        .await;
    let mut names: Vec<String> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["name"].as_str().unwrap().to_owned())
        .collect();
    names.sort();
    names
}

async fn text(app: &App, id: &str, path: &str) -> Value {
    app.ok(id, "files", json!({ "do": "read", "path": path }))
        .await["text"]
        .clone()
}

async fn every_name_survives(server: SshServer) {
    let (app, id, home) = open(&server).await;
    let (app, id) = (&app, id.as_str());
    let files = async |request: Value| app.ok(id, "files", request).await;
    for (number, name) in NAMES.iter().enumerate() {
        let base = format!("{home}/case {number}");
        let (a, b) = (format!("{base}/a"), format!("{base}/b"));
        for folder in [&base, &a, &b] {
            files(json!({ "do": "create_folder", "path": folder })).await;
        }
        let path = format!("{a}/{name}");
        files(json!({ "do": "create_file", "path": path })).await;
        assert_eq!(names(app, id, &a).await, [*name]);
        assert_eq!(
            code(
                app.on(id, "files", json!({ "do": "create_file", "path": path }))
                    .await
            ),
            "exists"
        );

        // Saving twice, which also replaces the file through a temporary one.
        files(json!({ "do": "write", "path": path, "text": "needle $x\r\n'end", "version": null }))
            .await;
        assert_eq!(text(app, id, &path).await, "needle $x\r\n'end", "{name:?}");
        files(json!({ "do": "set_mode", "paths": [path], "mode": "640", "recursive": false }))
            .await;
        let properties = files(json!({ "do": "properties", "path": path })).await;
        assert_eq!(properties["mode"], "640");
        assert_eq!(properties["size"], 15);
        assert_eq!(
            files(json!({ "do": "checksums", "path": path })).await["md5"]
                .as_str()
                .unwrap()
                .len(),
            32
        );

        // Searching finds the file and reports its exact path.
        let found = files(json!({ "do": "search_content", "path": base, "text": "needle $x", "regex": false, "ignore_case": false })).await;
        // Search results come line by line, so a name with a line break cannot be complete.
        if !name.contains('\n') {
            assert_eq!(found[0]["path"], path, "{name:?}");
            assert_eq!(found[0]["line"], 1);
        }
        // BusyBox cannot search for a name that is not valid text.
        if server.flavor() == Flavor::Debian || !name.contains('\u{ef98}') {
            let found = files(json!({ "do": "search_names", "path": base, "text": name })).await;
            assert_eq!(found[0]["path"], path, "{name:?}");
        }

        // Copying, twice into the same place, then moving away and back under another name.
        files(json!({ "do": "copy", "paths": [path], "to": b, "keep_both": false })).await;
        let refused = app.on(
            id,
            "files",
            json!({ "do": "copy", "paths": [path], "to": b, "keep_both": false }),
        );
        assert_eq!(code(refused.await), "exists");
        files(json!({ "do": "copy", "paths": [path], "to": b, "keep_both": true })).await;
        assert_eq!(names(app, id, &b).await.len(), 2);
        files(json!({ "do": "rename", "path": path, "name": "other" })).await;
        files(json!({ "do": "rename", "path": format!("{a}/other"), "name": name })).await;
        assert_eq!(names(app, id, &a).await, [*name]);

        files(json!({ "do": "create_link", "path": format!("{base}/link"), "target": path })).await;
        let properties = files(json!({ "do": "properties", "path": format!("{base}/link") })).await;
        assert_eq!(properties["target"], path);

        // An archive and back.
        files(json!({ "do": "archive", "paths": [path], "format": "tar.gz", "name": "x.tar.gz" }))
            .await;
        let folder = files(json!({ "do": "extract", "path": format!("{a}/x.tar.gz") })).await;
        assert_eq!(names(app, id, folder.as_str().unwrap()).await, [*name]);

        // The trash and back.
        files(json!({ "do": "delete", "paths": [path], "permanent": false })).await;
        assert!(!names(app, id, &a).await.contains(&(*name).to_owned()));
        let trash = files(json!({ "do": "trash" })).await;
        assert_eq!(trash[0]["origin"], path, "{name:?}");
        files(json!({ "do": "restore", "id": trash[0]["id"], "name": null })).await;
        assert_eq!(text(app, id, &path).await, "needle $x\r\n'end");
        files(json!({ "do": "move", "paths": [path], "to": base, "keep_both": false })).await;
        files(json!({ "do": "delete", "paths": [format!("{base}/{name}")], "permanent": true }))
            .await;
        assert!(!names(app, id, &base).await.contains(&(*name).to_owned()));
    }
    assert_eq!(files(json!({ "do": "trash" })).await, json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn every_name_survives_on_debian() {
    if available_or_explain() {
        every_name_survives(debian().unwrap()).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn every_name_survives_on_alpine() {
    if available_or_explain() {
        every_name_survives(alpine().unwrap()).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn saving_loses_nothing() {
    if !available_or_explain() {
        return;
    }
    for server in [debian().unwrap(), alpine().unwrap()] {
        let (app, id, home) = open(&server).await;
        let (app, id) = (&app, id.as_str());
        let files = async |request: Value| app.ok(id, "files", request).await;
        let path = format!("{home}/.env");
        let write = |text: &str, version: &Value| json!({ "do": "write", "path": path, "text": text, "version": version });
        let read = || json!({ "do": "read", "path": path });

        // Windows line endings and no line break at the end come back byte for byte.
        server
            .exec_as(
                "deploy",
                r"printf 'A=1\r\nB=2' > ~/.env; chmod 640 ~/.env; ln -s .env ~/link",
            )
            .unwrap();
        let sum = || {
            server
                .exec_as("deploy", "sha256sum < ~/.env; stat -c '%a %U' ~/.env")
                .unwrap()
                .into_stdout()
                .unwrap()
        };
        let before = sum();
        let document = files(read()).await;
        assert_eq!(document["writable"], true);
        let saved = files(write(
            document["text"].as_str().unwrap(),
            &document["version"],
        ))
        .await;
        assert_eq!(sum(), before);
        let version = saved["version"].clone();
        assert_eq!(version, document["version"]);

        // Somebody else changes it: refused, nothing is lost, and overwriting on purpose works.
        server.exec_as("deploy", "echo C=3 > ~/.env").unwrap();
        assert_eq!(
            code(app.on(id, "files", write("mine", &version)).await),
            "file_changed"
        );
        assert_eq!(files(read()).await["text"], "C=3\n");
        files(write("DB=topsecret", &Value::Null)).await;
        let versions = files(json!({ "do": "versions", "path": path })).await;
        let older = files(json!({ "do": "version_text", "id": versions[0]["id"] })).await;
        assert_eq!(older, "C=3\n");
        assert_eq!(
            versions.as_array().unwrap().len(),
            1,
            "an unchanged save keeps no version"
        );

        // Neither the log nor the history file contains the text.
        files(write("other", &Value::Null)).await;
        let log = app
            .app(json!({ "do": "activity", "server": null, "text": "", "before": null }))
            .await
            .unwrap();
        assert!(!log.to_string().contains("topsecret"));
        for file in std::fs::read_dir(app.folder.path()).unwrap() {
            let content = std::fs::read(file.unwrap().path()).unwrap();
            assert!(!content.windows(9).any(|part| part == b"topsecret"));
        }

        // Saving through a link changes the file and keeps the link.
        files(json!({ "do": "write", "path": format!("{home}/link"), "text": "via link", "version": null })).await;
        let state = server
            .exec_as(
                "deploy",
                "cat ~/.env; test -L ~/link && echo ' still a link'",
            )
            .unwrap();
        assert_eq!(state.into_stdout().unwrap().trim(), "via link still a link");

        // A writable file in a folder that is not, and a file of root through sudo.
        server.exec_root("mkdir /srv/locked; echo x > /srv/locked/open; chmod 666 /srv/locked/open; echo y > /srv/locked/root; chmod 640 /srv/locked/root").unwrap();
        files(json!({ "do": "write", "path": "/srv/locked/open", "text": "new", "version": null }))
            .await;
        assert_eq!(
            code(
                app.on(
                    id,
                    "files",
                    json!({ "do": "read", "path": "/srv/locked/root" })
                )
                .await
            ),
            "permission_denied"
        );
        assert_eq!(
            files(json!({ "do": "read", "path": "/srv/locked/root", "root": true })).await["text"],
            "y\n"
        );
        files(json!({ "do": "write", "path": "/srv/locked/root", "text": "z", "version": null, "root": true })).await;
        let state = server.exec_root("cat /srv/locked/open /srv/locked/root; stat -c ' %a %U' /srv/locked/root; ls -A /srv/locked").unwrap();
        assert_eq!(state.into_stdout().unwrap(), "newz 640 root\nopen\nroot\n");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn files_that_are_not_text_and_large_ones() {
    if !available_or_explain() {
        return;
    }
    let server = debian().unwrap();
    let (app, id, home) = open(&server).await;
    server
        .exec_as("deploy", "printf 'a\\0b' > ~/bin; printf 'caf\\351' > ~/latin; yes é | head -c 6000000 > ~/six; yes é | head -c 9000001 > ~/nine")
        .unwrap();
    let read = async |name: &str| {
        app.ok(
            &id,
            "files",
            json!({ "do": "read", "path": format!("{home}/{name}") }),
        )
        .await
    };
    for name in ["bin", "latin"] {
        let document = read(name).await;
        assert_eq!(
            (&document["binary"], &document["text"]),
            (&json!(true), &json!("")),
            "{name}"
        );
    }
    let six = read("six").await;
    assert_eq!(
        (&six["writable"], &six["truncated"]),
        (&json!(false), &json!(false))
    );
    let nine = read("nine").await;
    assert_eq!(
        (&nine["truncated"], &nine["binary"]),
        (&json!(true), &json!(false))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_trash_never_overwrites_and_says_when_it_cannot() {
    if !available_or_explain() {
        return;
    }
    let server = debian().unwrap();
    let (app, id, home) = open(&server).await;
    let files = async |request: Value| app.ok(&id, "files", request).await;
    let path = format!("{home}/note");
    server.exec_as("deploy", "echo old > ~/note").unwrap();
    files(json!({ "do": "delete", "paths": [path], "permanent": false })).await;
    server.exec_as("deploy", "echo new > ~/note").unwrap();
    let item = files(json!({ "do": "trash" })).await[0]["id"].clone();
    let refused = app
        .on(
            &id,
            "files",
            json!({ "do": "restore", "id": item, "name": null }),
        )
        .await;
    assert_eq!(code(refused), "exists");
    files(json!({ "do": "restore", "id": item, "name": "note (restored)" })).await;
    let state = server
        .exec_as("deploy", "cat ~/note ~/note\\ \\(restored\\)")
        .unwrap();
    assert_eq!(state.into_stdout().unwrap(), "new\nold\n");

    // Another disk: refused as a whole, and nothing is deleted.
    server.exec_as("deploy", "echo x > /dev/shm/other").unwrap();
    let refused = app
        .on(
            &id,
            "files",
            json!({ "do": "delete", "paths": [path, "/dev/shm/other"], "permanent": false }),
        )
        .await;
    assert_eq!(code(refused), "cannot_trash");
    assert!(
        server
            .exec_as("deploy", "ls ~/note /dev/shm/other")
            .unwrap()
            .success()
    );

    files(json!({ "do": "delete", "paths": [path], "permanent": false })).await;
    files(json!({ "do": "empty_trash" })).await;
    assert_eq!(files(json!({ "do": "trash" })).await, json!([]));
    for system in ["/", "/etc", "/home/../etc"] {
        let refused = app
            .on(
                &id,
                "files",
                json!({ "do": "delete", "paths": [system], "permanent": true }),
            )
            .await;
        assert_eq!(code(refused), "invalid_input", "{system}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn large_folders_links_owners_and_root() {
    if !available_or_explain() {
        return;
    }
    for server in [debian().unwrap(), alpine().unwrap()] {
        let (app, id, home) = open(&server).await;
        let files = async |request: Value| app.ok(&id, "files", request).await;
        server.exec_as("deploy", "mkdir ~/many && cd ~/many && seq 10000 | xargs touch; ln -s many ~/shortcut; ln -s nowhere ~/broken; mkdir -p ~/sizes/in && head -c 300000 /dev/zero > ~/sizes/in/x").unwrap();
        let started = std::time::Instant::now();
        assert_eq!(
            names(&app, &id, &format!("{home}/many")).await.len(),
            10_000
        );
        assert!(started.elapsed().as_secs() < 5, "{:?}", started.elapsed());
        let list = files(json!({ "do": "list", "path": home })).await;
        let entry = |name: &str| {
            list.as_array()
                .unwrap()
                .iter()
                .find(|entry| entry["name"] == name)
                .unwrap()
                .clone()
        };
        assert_eq!(
            (&entry("shortcut")["kind"], &entry("shortcut")["link"]),
            (&json!("folder"), &json!(true))
        );
        assert_eq!(
            (&entry("broken")["kind"], &entry("many")["owner"]),
            (&json!("other"), &json!("deploy"))
        );
        let size = files(json!({ "do": "size", "path": format!("{home}/sizes") })).await;
        assert!(
            (300_000..400_000).contains(&size.as_u64().unwrap()),
            "{size}"
        );
        // A folder cannot be copied into itself.
        let refused = app.on(&id, "files", json!({ "do": "copy", "paths": [format!("{home}/sizes")], "to": format!("{home}/sizes/in"), "keep_both": false })).await;
        assert_eq!(code(refused), "invalid_input");

        // What this user may not see is reached through sudo, also with a wrong password first.
        server
            .exec_root("mkdir -m 700 /srv/private && echo x > /srv/private/file")
            .unwrap();
        let refused = app
            .on(
                &id,
                "files",
                json!({ "do": "list", "path": "/srv/private" }),
            )
            .await;
        assert_eq!(code(refused), "permission_denied");
        let list = files(json!({ "do": "list", "path": "/srv/private", "root": true })).await;
        assert_eq!(
            (&list[0]["name"], &list[0]["owner"]),
            (&json!("file"), &json!("root"))
        );
        files(json!({ "do": "set_owner", "paths": ["/srv/private"], "owner": "deploy:", "recursive": true, "root": true })).await;
        assert_eq!(names(&app, &id, "/srv/private").await, ["file"]);
        let wrong = app
            .save(
                &server,
                accounts::VYRON,
                json!({ "sudo": { "kind": "saved", "password": "wrong" } }),
            )
            .await;
        app.connect(&wrong).await;
        let refused = app
            .on(
                &wrong,
                "files",
                json!({ "do": "list", "path": "/root", "root": true }),
            )
            .await;
        assert_eq!(code(refused), "sudo_refused");
    }
}
