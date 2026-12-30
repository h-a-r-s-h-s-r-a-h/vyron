//! Saved servers and their connections, through the same entrance the app uses.
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests")]

mod common;

use std::sync::LazyLock;
use std::time::{Duration, Instant};

use common::{App, code};
use serde_json::{Value, json};
use vyron_core::core::State;
use vyron_testkit::{KeyKind, SshServer, accounts, require_rig};

static DEBIAN: LazyLock<SshServer> = LazyLock::new(|| vyron_testkit::debian().unwrap());
static ALPINE: LazyLock<SshServer> = LazyLock::new(|| vyron_testkit::alpine().unwrap());

#[tokio::test]
async fn connects_after_the_host_key_was_accepted_and_knows_the_server() {
    require_rig!();
    let app = App::new();
    let debian = app.open(&DEBIAN, accounts::VYRON).await;
    let alpine = app.open(&ALPINE, accounts::VYRON).await;
    let probe = app.ok(&debian, "server", json!({ "do": "probe" })).await;
    let tools = probe["tools"].as_array().unwrap();
    assert_eq!(probe["os_id"], "debian");
    assert_eq!(probe["user"], "vyron");
    assert!(tools.contains(&json!("git")) && tools.contains(&json!("bash")));
    let probe = app.ok(&alpine, "server", json!({ "do": "probe" })).await;
    assert_eq!(probe["os_id"], "alpine");
    assert!(probe["cpus"].as_u64().unwrap() > 0);
    assert!(
        !probe["tools"]
            .as_array()
            .unwrap()
            .contains(&json!("systemd"))
    );
}

#[tokio::test]
async fn secrets_never_reach_the_interface_or_the_history() {
    require_rig!();
    let app = App::new();
    let id = app.open(&DEBIAN, accounts::VYRON).await;
    app.ok(&id, "server", json!({ "do": "probe" })).await;
    let password = accounts::VYRON.password;
    let overview = app.app(json!({ "do": "overview" })).await.unwrap();
    assert!(!overview.to_string().contains(password));
    let mut server = overview["servers"][0].clone();
    assert_eq!(server["login"]["auth"]["password"], true);

    // Sent back unchanged, the password stays.
    server["name"] = json!("renamed");
    app.app(json!({ "do": "save_server", "server": server }))
        .await
        .unwrap();
    app.ok(&id, "server", json!({ "do": "disconnect" })).await;
    app.connect(&id).await;
    let log = app
        .app(json!({ "do": "activity", "text": "" }))
        .await
        .unwrap();
    assert!(!log.as_array().unwrap().is_empty());
    for file in std::fs::read_dir(app.folder.path()).unwrap() {
        let bytes = std::fs::read(file.unwrap().path()).unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains(password));
    }
}

#[tokio::test]
async fn a_lost_connection_is_repaired_and_a_changed_key_is_not_accepted() {
    require_rig!();
    let server = vyron_testkit::debian().unwrap();
    let app = App::new();
    let id = app.open(&server, accounts::VYRON).await;
    server.stop_sshd().unwrap();
    app.wait_for(&id, State::Reconnecting).await;
    assert_eq!(
        code(app.on(&id, "server", json!({ "do": "probe" })).await),
        "disconnected"
    );
    server.start_sshd().unwrap();
    app.wait_for(&id, State::Connected).await;
    app.ok(&id, "server", json!({ "do": "probe" })).await;

    server.rotate_host_keys().unwrap();
    app.wait_for(&id, State::Failed).await;
    let status = app.core.session(&id).unwrap().status();
    assert_eq!(status.error.unwrap().code.as_str(), "host_key_changed");
    assert!(status.host_key.unwrap().trusted_fingerprint.is_some());
}

#[tokio::test]
async fn ten_servers_at_once_stay_responsive() {
    require_rig!();
    let app = App::new();
    let mut ids = Vec::new();
    for number in 0..10 {
        let server = if number % 2 == 0 { &DEBIAN } else { &ALPINE };
        ids.push(app.save(server, accounts::VYRON, json!({})).await);
    }
    for id in &ids {
        app.connect(id).await;
    }
    let start = Instant::now();
    let calls = ids.iter().map(|id| {
        let (core, id) = (app.core.clone(), id.clone());
        tokio::spawn(async move {
            core.call("server", Some(&id), json!({ "do": "probe" }))
                .await
                .unwrap()
        })
    });
    for call in calls.collect::<Vec<_>>() {
        call.await.unwrap();
    }
    assert!(start.elapsed() < Duration::from_secs(10));
    let start = Instant::now();
    app.app(json!({ "do": "overview" })).await.unwrap();
    assert!(start.elapsed() < Duration::from_millis(100));
}

#[tokio::test]
async fn a_shared_login_changes_every_server_that_uses_it() {
    require_rig!();
    let app = App::new();
    let old = DEBIAN
        .generate_key(accounts::DEPLOY.name, KeyKind::Ed25519, None)
        .unwrap();
    let new = DEBIAN
        .generate_key(accounts::DEPLOY.name, KeyKind::Ecdsa, None)
        .unwrap();
    let identity = |id: &Value, key: &str| {
        json!({ "do": "save_identity", "identity": { "id": id, "label": "Deploy",
            "username": accounts::DEPLOY.name,
            "auth": { "kind": "key", "private_key": key, "passphrase": null } } })
    };
    let id = app
        .app(identity(&json!(""), &old.private_openssh))
        .await
        .unwrap();
    let login = json!({ "login": { "kind": "identity", "id": id } });
    let first = app.save(&DEBIAN, accounts::DEPLOY, login.clone()).await;
    let second = app.save(&DEBIAN, accounts::DEPLOY, login).await;
    app.connect(&first).await;

    app.app(identity(&id, &new.private_openssh)).await.unwrap();
    let line = old.public_line.split(' ').nth(1).unwrap();
    DEBIAN
        .exec_root(&format!(
            "sed -i '\\#{line}#d' /home/{}/.ssh/authorized_keys",
            accounts::DEPLOY.name
        ))
        .unwrap()
        .into_stdout()
        .unwrap();
    app.ok(&first, "server", json!({ "do": "disconnect" }))
        .await;
    app.connect(&first).await;
    app.connect(&second).await;

    let error = app
        .app(json!({ "do": "delete_identity", "id": id }))
        .await
        .unwrap_err();
    assert!(error.hint.unwrap().contains("rig, rig"));
}

#[tokio::test]
async fn a_password_that_is_not_saved_is_asked_once_per_connection() {
    require_rig!();
    let server = vyron_testkit::debian().unwrap();
    let app = App::new();
    let account = accounts::VYRON;
    let id = app
        .save(
            &server,
            account,
            json!({ "sudo": { "kind": "ask" }, "login": { "kind": "own", "username": account.name,
                "auth": { "kind": "password", "password": null } } }),
        )
        .await;
    // The host key comes first: nothing is asked for a server nobody trusts yet.
    let (question, ()) = tokio::join!(app.answer(account.password), app.connect(&id));
    assert_eq!(question, "Password for vyron@127.0.0.1");
    server.stop_sshd().unwrap();
    app.wait_for(&id, State::Reconnecting).await;
    server.start_sshd().unwrap();
    app.wait_for(&id, State::Connected).await;
}

#[tokio::test]
async fn the_key_helper_switches_to_a_key_that_works() {
    require_rig!();
    let app = App::new();
    for server in [&*DEBIAN, &*ALPINE] {
        // An existing file whose last line has no end must survive.
        server
            .exec_as(
                accounts::PLAIN.name,
                "mkdir -p ~/.ssh && printf '# keep me' > ~/.ssh/authorized_keys",
            )
            .unwrap();
        let id = app.open(server, accounts::PLAIN).await;
        app.ok(&id, "server", json!({ "do": "use_key" })).await;
        let overview = app.app(json!({ "do": "overview" })).await.unwrap();
        let saved = overview["servers"].as_array().unwrap().last().unwrap();
        assert_eq!(saved["login"]["auth"]["kind"], "key");
        app.ok(&id, "server", json!({ "do": "disconnect" })).await;
        app.connect(&id).await;
        let file = server
            .exec_root(
                "cat /home/plain/.ssh/authorized_keys; stat -c %a /home/plain/.ssh/authorized_keys",
            )
            .unwrap()
            .stdout;
        assert!(file.starts_with("# keep me\nssh-ed25519 "), "{file}");
        assert!(file.ends_with("600\n"));
    }
}

#[tokio::test]
async fn a_failed_login_gives_diagnostics_without_secrets() {
    require_rig!();
    let app = App::new();
    let id = app
        .save(
            &DEBIAN,
            accounts::VYRON,
            json!({ "login": { "kind": "own", "username": "vyron",
                "auth": { "kind": "password", "password": "wrong-secret" } } }),
        )
        .await;
    for _ in 0..2 {
        app.ok(&id, "server", json!({ "do": "connect" })).await;
        app.wait_for(&id, State::Failed).await;
        if let Some(key) = app.core.session(&id).unwrap().status().host_key {
            app.app(
                json!({ "do": "trust_key", "host": key.host, "port": key.port, "key": key.key }),
            )
            .await
            .unwrap();
        }
    }
    let ask = |hide| json!({ "do": "diagnostics", "hide_host": hide });
    let text = app.ok(&id, "server", ask(false)).await.to_string();
    assert!(text.contains("Last stage reached: login"), "{text}");
    assert!(text.contains("still accepts: ") && text.contains("publickey"));
    assert!(text.contains("127.0.0.1") && !text.contains("wrong-secret"));
    assert!(
        !app.ok(&id, "server", ask(true))
            .await
            .to_string()
            .contains("127.0.0.1")
    );
}

#[tokio::test]
async fn read_only_and_locked_are_refused_before_anything_is_sent() {
    require_rig!();
    let app = App::new();
    let id = app
        .save(&DEBIAN, accounts::VYRON, json!({ "read_only": true }))
        .await;
    app.connect(&id).await;
    assert_eq!(
        code(app.on(&id, "server", json!({ "do": "use_key" })).await),
        "server_read_only"
    );
    app.ok(&id, "server", json!({ "do": "probe" })).await;
    app.core.lock();
    for (area, request) in [("server", "probe"), ("app", "overview")] {
        assert_eq!(
            code(app.on(&id, area, json!({ "do": request })).await),
            "vault_locked"
        );
    }
}

#[tokio::test]
async fn jump_hosts_in_a_circle_and_deleting_one_in_use_are_refused() {
    require_rig!();
    let app = App::new();
    let first = app.save(&DEBIAN, accounts::VYRON, json!({})).await;
    let second = app
        .save(
            &ALPINE,
            accounts::VYRON,
            json!({ "name": "inner", "jump": first }),
        )
        .await;
    let circle = json!({ "do": "save_server", "server": {
        "id": first, "name": "x", "host": "h", "port": 22, "jump": second,
        "login": { "kind": "own", "username": "u", "auth": { "kind": "agent" } } } });
    assert_eq!(code(app.app(circle).await), "invalid_input");
    let error = app
        .app(json!({ "do": "delete_server", "id": first }))
        .await
        .unwrap_err();
    assert!(error.hint.unwrap().contains("inner"));
}
