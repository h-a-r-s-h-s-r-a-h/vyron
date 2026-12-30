//! Web servers, certificates, cron, firewalls, updates, power and snippets on real servers.
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests")]

mod common;

use std::time::{Duration, Instant};

use common::{App, code};
use serde_json::{Value, json};
use vyron_testkit::{SshServer, accounts, alpine, require_rig, systemd};

fn root(server: &SshServer, script: &str) -> String {
    let output = server.exec_root(script).unwrap();
    assert!(output.success(), "{script}: {output:?}");
    output.stdout.trim().to_owned()
}

#[tokio::test(flavor = "multi_thread")]
async fn web_servers_and_certificates() {
    require_rig!();
    let server = systemd().unwrap();
    root(
        &server,
        "cd /etc/ssl && openssl req -x509 -newkey rsa:2048 -nodes -days 10 -subj '/CN=shop.example' \
           -addext 'subjectAltName=DNS:shop.example,DNS:www.shop.example' -keyout shop.key -out shop.pem 2>/dev/null
         printf 'server {\\n listen 443 ssl;\\n server_name shop.example www.shop.example;\\n ssl_certificate /etc/ssl/shop.pem;\\n ssl_certificate_key /etc/ssl/shop.key;\\n return 200 shop;\\n}\\n' > /etc/nginx/sites-available/shop
         ln -s /etc/nginx/sites-available/shop /etc/nginx/sites-enabled/shop
         printf 'server { listen 81; return 200 other; }\\n' > '/etc/nginx/sites-available/the other'
         systemctl reload nginx",
    );
    let app = App::new();
    let id = app.open(&server, accounts::VYRON).await;
    let web = async |request: Value| app.on(&id, "web", request).await;

    let servers = web(json!({ "do": "list" })).await.unwrap();
    let kinds: Vec<_> = servers
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["nginx", "apache", "caddy", "php", "ssh"]);
    let site = |servers: &Value, path: &str| {
        servers[0]["sites"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["path"] == path)
            .unwrap()
            .clone()
    };
    let shop = site(&servers, "/etc/nginx/sites-available/shop");
    assert_eq!(shop["names"], json!(["shop.example", "www.shop.example"]));
    let other = "/etc/nginx/sites-available/the other";
    assert_eq!(site(&servers, other)["enabled"], false);

    // On, and it answers; a wrong one is taken back.
    let switch =
        |path: &str, on: bool| json!({ "do": "switch", "kind": "nginx", "path": path, "on": on });
    web(switch(other, true)).await.unwrap();
    assert_eq!(
        root(
            &server,
            "curl -s --retry 5 --retry-connrefused localhost:81"
        ),
        "other"
    );
    web(switch(other, false)).await.unwrap();
    root(
        &server,
        "echo 'server { nonsense; }' > '/etc/nginx/sites-available/wrong'",
    );
    let error = web(switch("/etc/nginx/sites-available/wrong", true))
        .await
        .unwrap_err();
    assert_eq!(error.code.to_string(), "test_failed");
    assert!(error.detail.unwrap().contains("nonsense"));
    assert_eq!(
        root(&server, "ls /etc/nginx/sites-enabled"),
        "default\nshop"
    );
    for kind in kinds {
        web(json!({ "do": "test", "kind": kind })).await.unwrap();
        let shown = web(json!({ "do": "show", "kind": kind })).await.unwrap();
        assert!(shown.as_str().unwrap().len() > 100, "{kind}: {shown}");
    }
    for kind in ["nginx", "php", "ssh"] {
        web(json!({ "do": "test", "kind": kind, "reload": true }))
            .await
            .unwrap();
    }

    // Saving a wrong file in the editor puts the old one back.
    let path = "/etc/nginx/sites-available/shop";
    let file = app
        .ok(
            &id,
            "files",
            json!({ "do": "read", "path": path, "root": true }),
        )
        .await;
    let save = |text: String, version: &Value| json!({ "do": "write", "path": path, "text": text, "version": version, "root": true, "test": true });
    let text = file["text"].as_str().unwrap();
    let error = app
        .on(
            &id,
            "files",
            save(text.replace("return", "retrun"), &file["version"]),
        )
        .await
        .unwrap_err();
    assert_eq!(error.code.to_string(), "test_failed");
    let again = app
        .ok(
            &id,
            "files",
            json!({ "do": "read", "path": path, "root": true }),
        )
        .await;
    assert_eq!(again["text"], file["text"]);
    let saved = app
        .ok(
            &id,
            "files",
            save(text.replace("200 shop", "200 new"), &again["version"]),
        )
        .await;
    assert_eq!(saved["tested"], "nginx");

    // Certificates: from the file, and as visitors see them.
    let used = &servers[0]["certificates"];
    let list = web(json!({ "do": "certificates", "paths": used, "root": true }))
        .await
        .unwrap();
    assert_eq!(
        list[0]["names"],
        json!(["shop.example", "www.shop.example"])
    );
    #[allow(clippy::cast_possible_wrap, reason = "seconds")]
    let now = std::time::UNIX_EPOCH.elapsed().unwrap().as_secs() as i64;
    let days = (list[0]["expires"].as_i64().unwrap() - now) / 86_400;
    assert!((8..=10).contains(&days), "{list}");
    let served = web(json!({ "do": "served", "host": "localhost", "port": 443 }))
        .await
        .unwrap();
    assert_eq!(served["names"][0], "shop.example");
    assert!(
        served["problem"].as_str().unwrap().contains("self"),
        "{served}"
    );
    let refused = web(json!({ "do": "served", "host": "localhost", "port": 9 })).await;
    assert_eq!(code(refused), "remote");
    let facts = app.ok(&id, "metrics", json!({ "do": "facts" })).await;
    assert_eq!(facts["certificates"][0]["name"], "shop.example", "{facts}");
    let renew = app
        .watch(&id, json!({ "kind": "certificates", "dry_run": true }))
        .unwrap();
    assert_eq!(renew.over().await.exit, Some(0));
    assert!(
        renew.said().contains("No simulated renewals"),
        "{}",
        renew.said()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn cron_jobs() {
    require_rig!();
    let server = systemd().unwrap();
    let small = alpine().unwrap();
    let app = App::new();
    let id = app.open(&server, accounts::VYRON).await;
    let cron = async |id: &str, request: Value| app.on(id, "cron", request).await;
    let list = json!({ "do": "list" });

    let empty = cron(&id, list.clone()).await.unwrap();
    assert_eq!((&empty["text"], &empty["jobs"]), (&json!(""), &json!([])));
    let files = empty["files"].as_array().unwrap();
    assert!(
        files
            .iter()
            .any(|file| file["path"] == "/etc/crontab" && file["jobs"][0]["user"] == "root")
    );

    let text = "WHO='a b'\n0 3 * * * echo \"$WHO $LOGNAME\"; date +\\%Y; cat%hello\n#@daily off\n";
    let save = |text: &str, before: &str, root: bool| json!({ "do": "save", "text": text, "before": before, "root": root });
    cron(&id, save(text, "", false)).await.unwrap();
    let found = cron(&id, list.clone()).await.unwrap();
    assert_eq!(found["text"], text.trim_end());
    assert_eq!(found["jobs"][0]["words"], "Every day at 03:00");
    assert_eq!(found["jobs"][1]["enabled"], false);
    assert_eq!(server.exec_as("vyron", "crontab -l").unwrap().stdout, text);

    // Changed by somebody else meanwhile, and a mistake.
    let refused = cron(&id, save("", "0 4 * * * x", false)).await;
    assert_eq!(code(refused), "file_changed");
    let refused = cron(&id, save("0 25 * * * x", text, false))
        .await
        .unwrap_err();
    assert!(refused.message.starts_with("Line 1"), "{refused:?}");
    assert_eq!(server.exec_as("vyron", "crontab -l").unwrap().stdout, text);

    let run = app
        .watch(&id, json!({ "kind": "cron_job", "text": text, "line": 1 }))
        .unwrap();
    assert_eq!(run.over().await.exit, Some(0));
    let said = run.said();
    assert!(
        said.starts_with("a b vyron\n20") && said.ends_with("hello\n"),
        "{said}"
    );

    // Root has its own.
    cron(&id, save("@reboot true", "", true)).await.unwrap();
    assert_eq!(root(&server, "crontab -l"), "@reboot true");
    let words = cron(
        &id,
        json!({ "do": "explain", "schedule": "*/5 * * * *", "now": found["now"] }),
    )
    .await
    .unwrap();
    assert_eq!(words["words"], "Every 5 minutes");

    // The same with BusyBox.
    let id = app.open(&small, accounts::VYRON).await;
    let before = cron(&id, json!({ "do": "list", "root": true }))
        .await
        .unwrap();
    let before = before["text"].as_str().unwrap().to_owned();
    let changed = format!("{before}\n5 5 * * * true");
    cron(&id, save(&changed, &before, true)).await.unwrap();
    let now = cron(&id, json!({ "do": "list", "root": true }))
        .await
        .unwrap();
    assert_eq!(now["text"], changed);
}

#[tokio::test(flavor = "multi_thread")]
async fn firewalls() {
    require_rig!();
    let server = systemd().unwrap();
    let app = App::new();
    let id = app.open(&server, accounts::VYRON).await;
    let firewall = async |request: Value| app.on(&id, "firewall", request).await;
    let add = |verdict: &str, port: &str, protocol: &str, from: &str| json!({ "do": "add", "verdict": verdict, "port": port, "protocol": protocol, "from": from });
    let status = async |raw: bool| {
        firewall(json!({ "do": "status", "raw": raw }))
            .await
            .unwrap()
    };

    let start = status(false).await;
    assert_eq!(
        (&start["tool"], &start["active"], &start["admitted"]),
        (&json!("ufw"), &json!(false), &json!(false))
    );
    assert_eq!(start["login"]["port"], 22);
    // Without a rule for SSH it does not go on.
    let refused = firewall(json!({ "do": "enable" })).await.unwrap_err();
    assert!(
        refused.message.contains("No rule lets SSH in"),
        "{refused:?}"
    );
    firewall(json!({ "do": "enable", "allow_ssh": true }))
        .await
        .unwrap();
    firewall(add("allow", "5432", "tcp", "10.0.0.0/8"))
        .await
        .unwrap();
    firewall(add("allow", "6000:6007", "udp", ""))
        .await
        .unwrap();
    let now = status(true).await;
    assert_eq!(
        (&now["active"], &now["admitted"], &now["default"]),
        (&json!(true), &json!(true), &json!("deny"))
    );
    assert!(now["raw"].as_str().unwrap().contains("5432"), "{now}");
    let rule = |now: &Value, port: &str| {
        now["rules"]
            .as_array()
            .unwrap()
            .iter()
            .find(|rule| rule["port"] == port)
            .unwrap()["id"]
            .clone()
    };
    let refused = firewall(json!({ "do": "delete", "id": rule(&now, "22") }))
        .await
        .unwrap_err();
    assert!(
        refused.message.contains("keeps the SSH port open"),
        "{refused:?}"
    );
    assert_eq!(
        code(firewall(add("deny", "22", "", "")).await),
        "invalid_input"
    );
    firewall(json!({ "do": "delete", "id": rule(&now, "5432") }))
        .await
        .unwrap();
    // With a second way in, the first may go.
    firewall(add("allow", "20:25", "tcp", "")).await.unwrap();
    firewall(json!({ "do": "delete", "id": rule(&now, "22") }))
        .await
        .unwrap();
    let left = status(false).await;
    assert_eq!(left["rules"].as_array().unwrap().len(), 2, "{left}");
    // Still connected and still able to log in.
    let other = App::new();
    other.open(&server, accounts::DEPLOY).await;
    firewall(json!({ "do": "disable" })).await.unwrap();

    // firewalld, once it runs.
    root(&server, "systemctl start firewalld");
    let zone = status(false).await;
    assert_eq!(
        (&zone["tool"], &zone["active"], &zone["admitted"]),
        (&json!("firewalld"), &json!(true), &json!(true))
    );
    let ssh = rule(&zone, "ssh");
    assert_eq!(
        code(firewall(json!({ "do": "delete", "id": ssh })).await),
        "invalid_input"
    );
    firewall(add("allow", "8080", "tcp", "")).await.unwrap();
    firewall(add("reject", "5432", "tcp", "10.0.0.0/8"))
        .await
        .unwrap();
    let zone = status(false).await;
    assert_eq!(
        root(
            &server,
            "firewall-cmd --permanent --list-ports; firewall-cmd --list-ports"
        ),
        "8080/tcp\n8080/tcp"
    );
    for port in ["8080", "5432"] {
        firewall(json!({ "do": "delete", "id": rule(&zone, port) }))
            .await
            .unwrap();
    }
    assert_eq!(
        root(
            &server,
            "firewall-cmd --permanent --list-ports; firewall-cmd --list-rich-rules"
        ),
        ""
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn updates_and_power() {
    require_rig!();
    let server = systemd().unwrap();
    // An older version than the one in the sources: the server only believes it.
    root(
        &server,
        "sed -i '/^Package: gzip$/,/^$/s/^Version: .*/Version: 1.0-1/' /var/lib/dpkg/status; touch /run/reboot-required",
    );
    let app = App::new();
    let id = app.open(&server, accounts::VYRON).await;
    let packages = async |request: Value| app.on(&id, "packages", request).await;
    let before = packages(json!({ "do": "list" })).await.unwrap();
    assert_eq!(
        (&before["manager"], &before["reboot"]),
        (&json!("apt"), &json!(true))
    );
    packages(json!({ "do": "refresh" })).await.unwrap();
    let found = packages(json!({ "do": "list", "root": true }))
        .await
        .unwrap();
    let gzip = found["packages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "gzip");
    assert_eq!(gzip.unwrap()["from"], "1.0-1", "{found}");
    assert_eq!(found["command"], "sudo apt upgrade");

    // The update itself runs where the user can watch it.
    let terminal = app
        .watch(&id, json!({ "kind": "terminal", "columns": 100, "rows": 30, "run": "echo from-vyron; id -un" }))
        .unwrap();
    terminal.wait_for("from-vyron\r\nvyron").await;
    app.core.stream_close(terminal.id);

    packages(json!({ "do": "power", "action": "shutdown" }))
        .await
        .unwrap();
    let end = Instant::now() + Duration::from_secs(30);
    while server
        .exec_root("true")
        .is_ok_and(|output| output.success())
    {
        assert!(Instant::now() < end, "the server still runs");
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn snippets() {
    require_rig!();
    let server = alpine().unwrap();
    let app = App::new();
    let variables = json!({ "variables": [{ "name": "app", "value": "/tmp/my app" }] });
    let id = app.save(&server, accounts::DEPLOY, variables).await;
    app.connect(&id).await;
    let snippet = |script: &str| json!({ "id": "", "name": "Test", "script": script });
    let id_of = app
        .app(json!({ "do": "save_snippet", "snippet": snippet("mkdir -p {{app}}; echo {{what}}") }))
        .await
        .unwrap();
    let overview = app.app(json!({ "do": "overview" })).await.unwrap();
    let saved = &overview["snippets"][0];
    assert_eq!(saved["id"], id_of);
    let refused = app
        .app(json!({ "do": "save_snippet", "snippet": snippet("echo '{{x}}'") }))
        .await;
    assert_eq!(code(refused), "invalid_input");

    let open = |snippet: &Value, values: Value| json!({ "kind": "snippet", "snippet": snippet, "values": values });
    let run = app
        .watch(&id, open(saved, json!({ "what": "$(id) hunter22" })))
        .unwrap();
    assert_eq!(run.over().await.exit, Some(0));
    assert!(run.said().contains("$(id) hunter22"), "{}", run.said());
    assert!(
        server
            .exec_as("deploy", "test -d '/tmp/my app'")
            .unwrap()
            .success()
    );
    // What was filled in is not in the log.
    let log = app
        .app(json!({ "do": "activity", "text": "", "before": null }))
        .await
        .unwrap();
    assert!(
        log.to_string().contains("{{what}}") && !log.to_string().contains("hunter22"),
        "{log}"
    );

    let mut as_root = snippet("id -un; pwd; ls {{files}}");
    as_root["root"] = json!(true);
    as_root["folder"] = json!("/etc");
    let mut request = open(&as_root, json!({}));
    request["files"] = json!(["/etc/hostname"]);
    let run = app.watch(&id, request.clone()).unwrap();
    assert_eq!(run.over().await.exit, Some(0));
    assert_eq!(run.said(), "root\n/etc\n/etc/hostname\n");
    request["do"] = json!("expand");
    let text = app.ok(&id, "snippets", request).await;
    assert_eq!(text, "id -un; pwd; ls '/etc/hostname'");
    let missing = app.core.open_stream(&id, open(saved, json!({})), |_| {});
    assert!(missing.unwrap_err().message.contains("what"));
    app.app(json!({ "do": "delete_snippet", "id": id_of }))
        .await
        .unwrap();
}
