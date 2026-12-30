//! Network, disks, users, security, name and clock, replacing, copying between servers, and
//! access logs, on real servers.
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests")]

mod common;

use common::{App, code};
use serde_json::{Value, json};
use vyron_testkit::{SshServer, accounts, alpine, debian, require_rig, systemd};

fn root(server: &SshServer, script: &str) -> String {
    let output = server.exec_root(script).unwrap();
    assert!(output.success(), "{script}: {output:?}");
    output.stdout.trim().to_owned()
}

fn texts(list: &Value, field: &str) -> Vec<String> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|entry| entry[field].as_str().unwrap().to_owned())
        .collect()
}

async fn run(app: &App, id: &str, request: Value) -> (Option<i32>, String) {
    let run = app.watch(id, request).unwrap();
    let end = run.over().await;
    let error = end.error.map(|e| format!("{e:?}")).unwrap_or_default();
    (end.exit, format!("{}{error}", run.said()))
}

#[tokio::test(flavor = "multi_thread")]
async fn network() {
    require_rig!();
    let (big, small) = (systemd().unwrap(), alpine().unwrap());
    root(&big, "echo '127.0.0.1 shop.test' >> /etc/hosts");
    let app = App::new();
    for (server, full) in [(&big, true), (&small, false)] {
        let id = app.open(server, accounts::VYRON).await;
        let ask = async |tool: Value| {
            let mut request = tool;
            request["kind"] = json!("network");
            run(&app, &id, request).await
        };
        let setup = app.ok(&id, "network", json!({ "do": "look" })).await;
        assert!(setup["routes"].to_string().contains("default"), "{setup}");
        assert!(
            setup["resolvers"].to_string().contains("nameserver"),
            "{setup}"
        );
        assert!(setup["addresses"].to_string().contains("127.0.0.1"));

        let (exit, said) = ask(json!({ "tool": "port", "host": "127.0.0.1", "port": 22 })).await;
        assert!(exit == Some(0) && said.contains("answers"), "{said}");
        let (exit, said) = ask(json!({ "tool": "port", "host": "127.0.0.1", "port": 1 })).await;
        assert!(
            exit == Some(1) && said.contains("does not answer"),
            "{said}"
        );
        let (_, said) = ask(json!({ "tool": "lookup", "host": "a.test", "record": "A" })).await;
        assert!(said.contains("nameserver"), "{said}");
        if full {
            let (exit, said) =
                ask(json!({ "tool": "http", "url": "http://shop.test/?a=1&b=2" })).await;
            assert_eq!(exit, Some(0), "{said}");
            assert!(
                said.contains("200 OK") && said.contains("First byte after"),
                "{said}"
            );
            let (_, said) = ask(json!({ "tool": "trace", "host": "127.0.0.1" })).await;
            assert!(said.contains("127.0.0.1"), "{said}");
        }
        let bad = app.watch(
            &id,
            json!({ "kind": "network", "tool": "ping", "host": "-f x" }),
        );
        assert!(bad.is_err());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn disks() {
    require_rig!();
    let (big, small) = (systemd().unwrap(), alpine().unwrap());
    let app = App::new();
    for server in [&big, &small] {
        root(
            server,
            "mkdir -p '/srv/a b/deep' /srv/tiny
             dd if=/dev/zero of='/srv/a b/deep/film one' bs=1M count=20 2>/dev/null
             dd if=/dev/zero of=/srv/here bs=1M count=3 2>/dev/null
             dd if=/dev/zero of=/tmp/gone bs=1M count=2 2>/dev/null
             (exec 9</tmp/gone; rm /tmp/gone; exec sleep 600) >/dev/null 2>&1 </dev/null &
             sleep 0.3; echo x > /var/log/old.log; gzip /var/log/old.log",
        );
        let id = app.open(server, accounts::VYRON).await;
        let disks = async |request: Value| app.ok(&id, "disks", request).await;
        let list = disks(json!({ "do": "list", "root": true })).await;
        assert!(list["mounts"].is_array() && list["swap"].is_array());
        let held = &list["held"][0];
        assert_eq!(held["path"], "/tmp/gone", "{list}");
        assert_eq!(held["program"], "sleep");

        let largest = disks(json!({ "do": "largest", "path": "/srv" })).await;
        assert_eq!(
            texts(&largest["inside"], "path")[..2],
            ["/srv/a b", "/srv/here"],
            "{largest}"
        );
        assert_eq!(texts(&largest["files"], "path"), ["/srv/a b/deep/film one"]);
        assert_eq!(largest["files"][0]["size"], 20 << 20);
        assert_eq!(largest["hidden"], false);

        let waste = disks(json!({ "do": "waste" })).await;
        assert!(
            texts(&waste, "what").contains(&"logs".to_owned()),
            "{waste}"
        );
        disks(json!({ "do": "clean", "what": "logs" })).await;
        disks(json!({ "do": "clean", "what": "packages" })).await;
        assert_eq!(root(server, "ls /var/log | grep -c old.log || true"), "0");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn users_keys_and_sessions() {
    require_rig!();
    let (big, small) = (systemd().unwrap(), alpine().unwrap());
    let app = App::new();
    for server in [&big, &small] {
        let id = app.open(server, accounts::VYRON).await;
        let users = async |request: Value| app.on(&id, "users", request).await;
        let list = users(json!({ "do": "list" })).await.unwrap();
        let of = |list: &Value, name: &str| {
            list.as_array()
                .unwrap()
                .iter()
                .find(|user| user["name"] == name)
                .unwrap()
                .clone()
        };
        assert_eq!(of(&list, "deploy")["state"], Value::Null);
        root(server, "passwd -l deploy >/dev/null 2>&1");
        let list = users(json!({ "do": "list", "root": true })).await.unwrap();
        assert_eq!(of(&list, "deploy")["state"], "locked", "{list}");
        assert_eq!(of(&list, "vyron")["state"], "open");
        assert!(!list.to_string().contains("$y$") && !list.to_string().contains("$6$"));

        // Keys of somebody else, with options and a comment.
        let keys = async || {
            users(json!({ "do": "keys", "user": "deploy", "root": true }))
                .await
                .unwrap()
        };
        assert_eq!(keys().await, json!([]));
        let one =
            r#"command="echo \"a b\"" ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIAAA anna's laptop"#;
        let two = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIBBB work";
        for key in [one, two, two] {
            users(json!({ "do": "add_key", "user": "deploy", "key": key, "root": true }))
                .await
                .unwrap();
        }
        assert_eq!(texts(&keys().await, "comment"), ["anna's laptop", "work"]);
        let file = "/home/deploy/.ssh/authorized_keys";
        assert_eq!(
            root(server, &format!("stat -c '%U %a' {file}")),
            "deploy 600"
        );
        users(json!({ "do": "remove_key", "user": "deploy", "key": one, "root": true }))
            .await
            .unwrap();
        assert_eq!(texts(&keys().await, "line"), [two]);
        assert_eq!(
            root(server, &format!("stat -c '%U %a' {file}")),
            "deploy 600"
        );
        let bad = json!({ "do": "add_key", "user": "deploy", "key": "hello", "root": true });
        assert_eq!(code(users(bad).await), "invalid_input");
        let bad = json!({ "do": "keys", "user": "../x" });
        assert_eq!(code(users(bad).await), "invalid_input");

        // A second connection is ended, the own one is not.
        let other = App::new();
        let second = other.open(server, accounts::VYRON).await;
        // The server gives the process its name a moment after the login.
        let two = async {
            loop {
                let found = users(json!({ "do": "sessions" })).await.unwrap();
                if found.as_array().unwrap().len() == 2 {
                    return found;
                }
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
        };
        let sessions = tokio::time::timeout(std::time::Duration::from_secs(20), two)
            .await
            .unwrap();
        let sessions = sessions.as_array().unwrap();
        let pid = |own: bool| sessions.iter().find(|s| s["own"] == own).unwrap()["pid"].clone();
        let end = |pid: Value| json!({ "do": "end", "pid": pid });
        assert_eq!(code(users(end(pid(true))).await), "invalid_input");
        assert_eq!(code(users(end(json!(1))).await), "invalid_input");
        users(end(pid(false))).await.unwrap();
        let gone = async {
            while other
                .on(&second, "users", json!({ "do": "sessions" }))
                .await
                .is_ok()
            {
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
        };
        tokio::time::timeout(std::time::Duration::from_secs(20), gone)
            .await
            .unwrap();
        users(json!({ "do": "logins", "root": true }))
            .await
            .unwrap();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn security() {
    require_rig!();
    let (big, small) = (systemd().unwrap(), alpine().unwrap());
    let app = App::new();
    for server in [&big, &small] {
        root(
            server,
            "mkdir -p /srv/shop /srv/closed && chmod 755 /srv/shop && chmod 700 /srv/closed
             echo SECRET=1 | tee /srv/shop/.env /srv/shop/.env.example /srv/closed/.env >/dev/null
             chmod 644 /srv/shop/.env /srv/closed/.env",
        );
        let id = app.open(server, accounts::VYRON).await;
        for with_root in [true, false] {
            let request = json!({ "do": "check", "root": with_root });
            let list = app.ok(&id, "security", request).await;
            let level = |name: &str| {
                list.as_array()
                    .unwrap()
                    .iter()
                    .find(|finding| finding["id"] == name)
                    .cloned()
                    .unwrap_or_default()
            };
            assert_eq!(level("root_login")["level"], "good", "{list}");
            assert_eq!(level("passwords")["level"], "notice");
            assert_eq!(level("secrets")["level"], "bad");
            assert_eq!(level("secrets")["lines"], json!(["/srv/shop/.env"]));
            assert!(!list.to_string().contains("SECRET"));
        }
    }

    let id = app.open(&big, accounts::VYRON).await;
    let security = async |request: Value| app.on(&id, "security", request).await;
    root(
        &big,
        "printf '[sshd]\\nenabled = true\\nbackend = systemd\\nbanaction = iptables-multiport\\n' > /etc/fail2ban/jail.d/test.conf
         systemctl start fail2ban; i=0; until fail2ban-client ping >/dev/null 2>&1; do i=$((i+1)); [ $i -lt 100 ] || exit 1; sleep 0.1; done",
    );
    let ban = |word: &str, address: &str| json!({ "do": word, "jail": "sshd", "address": address });
    security(ban("ban", "203.0.113.9")).await.unwrap();
    let jails = security(json!({ "do": "jails" })).await.unwrap();
    assert_eq!(jails[0]["name"], "sshd");
    assert_eq!(jails[0]["banned"], json!(["203.0.113.9"]));
    security(ban("unban", "203.0.113.9")).await.unwrap();
    let jails = security(json!({ "do": "jails" })).await.unwrap();
    assert_eq!(jails[0]["banned"], json!([]));
    let own = app.ok(&id, "firewall", json!({ "do": "status" })).await["login"]["from"].clone();
    let error = security(ban("ban", own.as_str().unwrap())).await;
    assert_eq!(code(error), "invalid_input");
}

#[tokio::test(flavor = "multi_thread")]
async fn name_clock_and_languages() {
    require_rig!();
    let (big, small, plain) = (systemd().unwrap(), alpine().unwrap(), debian().unwrap());
    let app = App::new();
    let id = app.open(&big, accounts::VYRON).await;
    let look = json!({ "do": "look" });
    let host = app.ok(&id, "host", look.clone()).await;
    assert_eq!(host["ahead"], 0, "{host}");
    assert!(host["zones"].as_array().unwrap().len() > 300);
    app.ok(
        &id,
        "host",
        json!({ "do": "set_zone", "zone": "Asia/Tokyo" }),
    )
    .await;
    let host = app.ok(&id, "host", look.clone()).await;
    assert_eq!(host["zone"], "Asia/Tokyo");
    let bad = json!({ "do": "set_zone", "zone": "Nowhere/City" });
    assert!(app.on(&id, "host", bad).await.is_err());
    let bad = json!({ "do": "set_name", "name": "a b" });
    assert_eq!(code(app.on(&id, "host", bad).await), "invalid_input");
    let tools = app.ok(&id, "host", json!({ "do": "runtimes" })).await;
    let names = texts(&tools, "name");
    assert!(
        names.contains(&"node".to_owned()) && names.contains(&"php".to_owned()),
        "{tools}"
    );
    let id = app.open(&small, accounts::VYRON).await;
    let host = app.ok(&id, "host", look).await;
    assert_eq!(host["ahead"], 0, "{host}");
    let tools = app.ok(&id, "host", json!({ "do": "runtimes" })).await;
    assert_eq!(texts(&tools, "name"), ["git"]);
    let id = app.open(&plain, accounts::VYRON).await;
    app.ok(&id, "host", json!({ "do": "runtimes" })).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn replacing_in_files() {
    require_rig!();
    let (big, small) = (debian().unwrap(), alpine().unwrap());
    let app = App::new();
    for server in [&big, &small] {
        let script = "mkdir -p ~/shop/node_modules ~/shop/'a b' && cd ~/shop
            printf 'url=http://old.test\\r\\nOLD.test and old.test\\n' > 'a b/it'\\''s.conf'
            echo old.test > plain; echo old.test > node_modules/x; printf 'old.test\\0' > binary; chmod 640 plain";
        assert!(server.exec_as("vyron", script).unwrap().success());
        let id = app.open(server, accounts::VYRON).await;
        let files = async |request: Value| app.on(&id, "files", request).await.unwrap();
        let what = json!({ "text": "old.test", "with": "new.test/$1&", "ignore_case": true });
        let mut preview = what.clone();
        preview["do"] = json!("replace_preview");
        preview["path"] = json!("/home/vyron/shop");
        let found = files(preview.clone()).await;
        assert_eq!(
            texts(&found["files"], "path"),
            ["/home/vyron/shop/a b/it's.conf", "/home/vyron/shop/plain"]
        );
        assert_eq!(found["files"][0]["count"], 3);
        assert_eq!(
            found["files"][0]["changes"][1]["after"],
            "new.test/$1& and new.test/$1&"
        );
        // One of them changes meanwhile.
        server
            .exec_as("vyron", "echo 'old.test!' > ~/shop/plain")
            .unwrap();
        let mut replace = what;
        replace["do"] = json!("replace");
        replace["files"] = json!(
            found["files"]
                .as_array()
                .unwrap()
                .iter()
                .map(|file| json!({ "path": file["path"], "version": file["version"] }))
                .collect::<Vec<_>>()
        );
        let done = files(replace).await;
        assert_eq!(done[0]["error"], Value::Null, "{done}");
        assert_eq!(done[1]["error"]["code"], "file_changed");
        let text = root(server, "cat /home/vyron/shop/a*/it*");
        assert_eq!(
            text,
            "url=http://new.test/$1&\r\nnew.test/$1& and new.test/$1&"
        );
        let path = json!({ "do": "versions", "path": "/home/vyron/shop/a b/it's.conf" });
        assert_eq!(files(path).await.as_array().unwrap().len(), 1);
        assert_eq!(files(preview).await["files"].as_array().unwrap().len(), 1);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn copying_between_servers() {
    require_rig!();
    let (big, small) = (debian().unwrap(), alpine().unwrap());
    let app = App::new();
    let one = app.open(&big, accounts::VYRON).await;
    let two = app.open(&small, accounts::VYRON).await;
    let script = "mkdir -p ~/'my shop/empty' && cd ~/'my shop'
        echo hello > \"it's\"; ln -s \"it's\" link; echo run > run.sh; chmod 755 run.sh; printf x > -dash
        head -c 30000000 /dev/urandom > large";
    assert!(big.exec_as("vyron", script).unwrap().success());
    let request = |from: &str, to_server: &str, delete: bool| {
        json!({
            "folder": from, "names": ["my shop"], "to_server": to_server,
            "to": "/home/vyron/copy of it", "delete": delete,
        })
    };
    let compare = async |id: &str, mut request: Value| {
        request["do"] = json!("compare");
        app.ok(id, "sync", request).await
    };
    let copy = async |id: &str, mut request: Value| {
        request["kind"] = json!("sync");
        let (exit, said) = run(&app, id, request).await;
        assert_eq!(exit, Some(0), "{said}");
        said
    };
    let there = request("/home/vyron", &two, false);
    let plan = compare(&one, there.clone()).await;
    assert_eq!(plan["new"]["count"], 7, "{plan}");
    let said = copy(&one, there.clone()).await;
    assert!(said.contains("31 MB copied"), "{said}");
    let sum = "cd ~/*/'my shop' 2>/dev/null || cd ~/'my shop'; cat large ./-dash \"it's\" | sha256sum; readlink link; stat -c %a run.sh; ls -d empty";
    let of = |server: &SshServer| server.exec_as("vyron", sum).unwrap().stdout;
    assert_eq!(of(&big), of(&small));

    // The second time only what changed; what is gone goes to the trash when asked.
    let plan = compare(&one, there.clone()).await;
    assert_eq!(plan["same"], 5, "{plan}");
    assert_eq!(
        (&plan["new"]["count"], &plan["changed"]["count"]),
        (&json!(0), &json!(0))
    );
    big.exec_as("vyron", "cd ~/'my shop'; rm run.sh; echo other > \"it's\"")
        .unwrap();
    let mirror = request("/home/vyron", &two, true);
    let plan = compare(&one, mirror.clone()).await;
    assert_eq!(plan["extra"]["names"], json!(["./my shop/run.sh"]));
    assert_eq!(plan["changed"]["names"], json!(["./my shop/it's"]));
    copy(&one, mirror).await;
    let list = small
        .exec_as("vyron", "cat ~/copy*/my*/it*; ls ~/copy*/my*/run.sh")
        .unwrap();
    assert_eq!(list.stdout, "other\n");
    let trash = app.ok(&two, "files", json!({ "do": "trash" })).await;
    assert_eq!(trash.as_array().unwrap().len(), 1);

    // Back again, from BusyBox to GNU.
    copy(&two, request("/home/vyron/copy of it", &one, false)).await;
    assert_eq!(
        of(&small),
        big.exec_as(
            "vyron",
            &sum.replace("cd ~/*/'my shop' 2>/dev/null ||", "cd ~/copy*/'my shop' ||")
        )
        .unwrap()
        .stdout
    );

    // A failure is told, and nothing hangs.
    let mut refused = request("/home/vyron", &two, false);
    refused["to"] = json!("/root/x");
    refused["kind"] = json!("sync");
    let (exit, said) = run(&app, &one, refused).await;
    assert!(
        exit.is_none() && said.contains("ermission denied"),
        "{said}"
    );
    let mut bad = request("/home/vyron", &two, false);
    bad["names"] = json!(["../x"]);
    bad["do"] = json!("compare");
    assert_eq!(code(app.on(&one, "sync", bad).await), "invalid_input");
}

#[tokio::test(flavor = "multi_thread")]
async fn access_logs() {
    require_rig!();
    let (big, small) = (systemd().unwrap(), alpine().unwrap());
    let app = App::new();
    let line = |address: &str, ask: &str, code: u16| {
        format!(
            "{address} - - [30/Dec/2026:10:00:00 +0000] \"{ask}\" {code} 12 \"-\" \"curl/8 (x)\"\n"
        )
    };
    let mut text = String::new();
    for _ in 0..3 {
        text += &line("203.0.113.7", "GET /shop?id=1 HTTP/1.1", 200);
    }
    text += &line("2001:db8::1", "POST /pay HTTP/1.1", 502);
    text += &line("203.0.113.7", "GET /wp-login.php HTTP/1.1", 404);
    text += "{\"level\":\"info\",\"request\":{\"remote_ip\":\"198.51.100.1\",\"uri\":\"/caddy?x\"},\"status\":500}\n";
    text += "something else\n";
    for server in [&big, &small] {
        root(
            server,
            &format!("mkdir -p /srv/log; cat > '/srv/log/access log' <<'EOF'\n{text}EOF"),
        );
        let id = app.open(server, accounts::VYRON).await;
        let request = json!({ "do": "summary", "path": "/srv/log/access log" });
        let found = app.ok(&id, "logs", request).await;
        assert_eq!(
            (&found["total"], &found["other"]),
            (&json!(6), &json!(1)),
            "{found}"
        );
        assert_eq!(found["paths"][0], json!({ "name": "/shop", "count": 3 }));
        assert_eq!(
            found["addresses"][0],
            json!({ "name": "203.0.113.7", "count": 4 })
        );
        assert_eq!(found["broken"].as_array().unwrap().len(), 2);
        assert_eq!(found["missing"][0]["name"], "/wp-login.php");
        assert_eq!(found["first"], "30/Dec/2026:10:00:00");
        let bad = json!({ "do": "summary", "path": "/etc/passwd" });
        assert_eq!(code(app.on(&id, "logs", bad).await), "invalid_input");
    }
}
