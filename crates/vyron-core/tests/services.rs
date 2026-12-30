//! Services and logs against real servers: systemd, OpenRC, Supervisor and PM2.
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

struct Services<'a> {
    app: &'a App,
    id: &'a str,
    manager: &'a str,
    root: bool,
}

impl Services<'_> {
    async fn find(&self, name: &str) -> Value {
        let request = json!({ "do": "list", "manager": self.manager, "root": self.root });
        let list = self.app.ok(self.id, "services", request).await;
        list.as_array()
            .unwrap()
            .iter()
            .find(|service| service["name"] == name)
            .cloned()
            .unwrap_or_else(|| panic!("no {name} in {list}"))
    }

    async fn act(&self, action: &str, names: &[&str]) {
        let request = json!({
            "do": "act", "manager": self.manager, "action": action, "names": names, "root": self.root,
        });
        self.app.ok(self.id, "services", request).await;
    }

    async fn until(&self, name: &str, state: &str) -> Value {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            let service = self.find(name).await;
            if service["state"] == state {
                return service;
            }
            assert!(Instant::now() < end, "{service}");
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn systemd_supervisor_and_pm2() {
    require_rig!();
    let server = systemd().unwrap();
    let app = App::new();
    let id = app.open(&server, accounts::VYRON).await;
    let managers = app.ok(&id, "services", json!({ "do": "managers" })).await;
    assert_eq!(managers, json!(["systemd", "supervisor", "pm2"]));

    let units = Services {
        app: &app,
        id: &id,
        manager: "systemd",
        root: false,
    };
    let ticker = units.find("ticker").await;
    assert_eq!(
        (&ticker["state"], &ticker["enabled"]),
        (&json!("running"), &json!(true))
    );
    assert!(ticker["age"].as_f64().unwrap() < 600.0, "{ticker}");
    assert!(ticker["memory"].as_u64().unwrap() > 1000, "{ticker}");
    assert_eq!(units.find("broken").await["state"], "failed");
    let apache = units.find("apache2").await;
    assert_eq!(
        (&apache["state"], &apache["enabled"]),
        (&json!("stopped"), &json!(false))
    );

    // Needs sudo, which asks for a password here.
    units.act("stop", &["ticker.service"]).await;
    units.until("ticker", "stopped").await;
    units.act("disable", &["ticker.service"]).await;
    assert_eq!(units.find("ticker").await["enabled"], false);
    units.act("enable", &["ticker.service"]).await;
    units.act("start", &["ticker.service"]).await;
    units.act("reload", &["ticker.service"]).await;
    units.until("ticker", "running").await;
    units
        .act("restart", &["ticker.service", "nginx.service"])
        .await;
    units.act("reset", &["broken.service"]).await;
    assert_eq!(units.find("broken").await["state"], "stopped");
    units.act("refresh", &[]).await;
    let failed = app
        .on(&id, "services", json!({ "do": "act", "manager": "systemd", "action": "start", "names": ["no-such.service"] }))
        .await
        .unwrap_err();
    assert!(failed.detail.unwrap().contains("not found"));

    let detail = app
        .ok(
            &id,
            "services",
            json!({ "do": "detail", "manager": "systemd", "name": "ticker.service" }),
        )
        .await;
    assert!(
        detail["status"]
            .as_str()
            .unwrap()
            .contains("active (running)")
    );
    let files: Vec<_> = detail["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap())
        .collect();
    assert_eq!(
        files,
        [
            "/etc/systemd/system/ticker.service",
            "/etc/systemd/system/ticker.service.d/limits.conf"
        ]
    );
    let timers = app.ok(&id, "services", json!({ "do": "timers" })).await;
    let nightly = timers
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == "nightly.timer")
        .unwrap();
    assert!(
        nightly["when"].as_str().unwrap().contains("*-*-* 03:00:00"),
        "{nightly}"
    );
    assert!(
        nightly["next"].as_str().unwrap().contains("03:00:00"),
        "{nightly}"
    );

    // Supervisor belongs to root.
    let refused = app
        .on(
            &id,
            "services",
            json!({ "do": "list", "manager": "supervisor" }),
        )
        .await;
    assert_eq!(code(refused), "permission_denied");
    let programs = Services {
        app: &app,
        id: &id,
        manager: "supervisor",
        root: true,
    };
    assert!(
        programs.until("queue", "running").await["pid"]
            .as_u64()
            .is_some()
    );
    programs.act("stop", &["queue"]).await;
    programs.until("queue", "stopped").await;
    root(
        &server,
        "sed 's/queue/mail/' /etc/supervisor/conf.d/queue.conf > /etc/supervisor/conf.d/mail.conf",
    );
    programs.act("refresh", &[]).await;
    programs.until("mail", "running").await;
    let log = app
        .watch(&id, json!({ "kind": "log", "what": "supervisor", "name": "mail", "root": true, "follow": true }))
        .unwrap();
    log.wait_for("working").await;
    app.core.stream_close(log.id);

    // PM2 of the user. Looking at the list does not start it.
    let node = Services {
        app: &app,
        id: &id,
        manager: "pm2",
        root: false,
    };
    let empty = app
        .ok(&id, "services", json!({ "do": "list", "manager": "pm2" }))
        .await;
    assert_eq!(empty, json!([]));
    assert_eq!(root(&server, "pgrep -c -f 'PM2.*God' || true"), "0");
    let started = server
        .exec_as("vyron", "cd; echo 'console.log(\"hello from node\"); setInterval(() => {}, 1000)' > api.js; SECRET=hunter22 pm2 start api.js")
        .unwrap();
    assert!(started.success(), "{started:?}");
    let api = node.until("api", "running").await;
    let number = api["id"].as_str().unwrap().to_owned();
    assert!(!api.to_string().contains("hunter22"));
    let log = app
        .watch(&id, json!({ "kind": "log", "what": "file", "paths": api["logs"], "tail": 100, "follow": true }))
        .unwrap();
    log.wait_for("hello from node").await;
    app.core.stream_close(log.id);
    let restarts = api["restarts"].as_u64().unwrap();
    node.act("restart", &[&number]).await;
    assert_eq!(node.until("api", "running").await["restarts"], restarts + 1);
    node.act("save", &[]).await;
    node.act("stop", &[&number]).await;
    assert_eq!(node.find("api").await["state"], "stopped");
    node.act("delete", &[&number]).await;
    let empty = app
        .ok(&id, "services", json!({ "do": "list", "manager": "pm2" }))
        .await;
    assert_eq!(empty, json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn openrc() {
    require_rig!();
    let server = alpine().unwrap();
    root(
        &server,
        "mkdir -p /run/openrc && touch /run/openrc/softlevel
         printf '#!/sbin/openrc-run\\ncommand=/bin/sleep\\ncommand_args=1000\\ncommand_background=yes\\npidfile=/run/dozer.pid\\n' > /etc/init.d/dozer
         chmod +x /etc/init.d/dozer",
    );
    let app = App::new();
    let id = app.open(&server, accounts::VYRON).await;
    let managers = app.ok(&id, "services", json!({ "do": "managers" })).await;
    assert_eq!(managers, json!(["openrc"]));
    let services = Services {
        app: &app,
        id: &id,
        manager: "openrc",
        root: false,
    };
    let dozer = services.find("dozer").await;
    assert_eq!(
        (&dozer["state"], &dozer["enabled"]),
        (&json!("stopped"), &json!(false))
    );
    services.act("start", &["dozer"]).await;
    services.act("enable", &["dozer"]).await;
    let dozer = services.until("dozer", "running").await;
    assert_eq!(dozer["enabled"], true);
    let detail = app
        .ok(
            &id,
            "services",
            json!({ "do": "detail", "manager": "openrc", "name": "dozer" }),
        )
        .await;
    assert_eq!(detail["files"][0]["path"], "/etc/init.d/dozer");
    services.act("stop", &["dozer"]).await;
    services.act("disable", &["dozer"]).await;
    services.until("dozer", "stopped").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn logs() {
    require_rig!();
    let server = systemd().unwrap();
    root(
        &server,
        "mkdir /srv/app /srv/app/daily && cd /srv/app
         printf 'one\\ntwo\\nthree\\n' > app.log
         printf 'an old Problem here\\n' | gzip > app.log.2.gz
         printf 'a newer problem\\nfine\\n' > app.log.1
         touch -d '3 days ago' app.log.2.gz; touch -d '1 day ago' app.log.1
         echo yesterday > daily/a.log; touch -d '1 day ago' daily/a.log; echo today > daily/b.log
         echo hidden > private.log; chmod 600 private.log
         chown -R vyron app.log daily",
    );
    let app = App::new();
    let id = app.save(&server, accounts::VYRON, json!({})).await;
    app.connect(&id).await;
    let all = async |request: Value| {
        let mut request = request;
        request["kind"] = json!("log");
        let log = app.watch(&id, request).unwrap();
        let end = log.over().await;
        (end.exit, log.said())
    };

    // Follows a file, also when it is replaced.
    let log = app
        .watch(&id, json!({ "kind": "log", "what": "file", "paths": ["/srv/app/app.log"], "tail": 2, "follow": true }))
        .unwrap();
    log.wait_for("three").await;
    assert!(!log.said().contains("one"));
    root(
        &server,
        "cd /srv/app; mv app.log app.log.0; echo after the rotation > app.log; chown vyron app.log",
    );
    log.wait_for("after the rotation").await;
    app.core.stream_close(log.id);
    let end = Instant::now() + Duration::from_secs(10);
    while root(&server, "pgrep -c -x tail || true") != "0" {
        assert!(Instant::now() < end, "tail goes on for nobody");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    let (_, said) = all(json!({ "what": "file", "paths": ["/srv/app/daily"], "tail": 10 })).await;
    assert_eq!(said, "today\n");
    let private =
        json!({ "what": "file", "paths": ["/srv/app/private.log"], "tail": 10, "follow": true });
    let (exit, said) = all(private.clone()).await;
    assert!(
        exit == Some(1) && said.contains("Permission denied"),
        "{said}"
    );
    let mut with_sudo = private;
    with_sudo["root"] = json!(true);
    with_sudo["follow"] = json!(false);
    assert_eq!(all(with_sudo).await.1, "hidden\n");

    let search = json!({ "what": "search", "path": "/srv/app/app.log", "words": "problem" });
    let (_, said) = all(search).await;
    let (old, new) = (
        said.find("an old Problem").unwrap(),
        said.find("a newer problem").unwrap(),
    );
    assert!(old < new, "{said}");
    assert!(said.contains("==> /srv/app/app.log.2.gz <=="), "{said}");
    let nothing = json!({ "what": "search", "path": "/srv/app/app.log", "words": "$(id)" });
    assert_eq!(all(nothing).await.1, "Nothing was found.\n");

    // The journal: without sudo this user sees almost nothing.
    let journal = json!({ "what": "journal", "unit": "ticker.service", "tail": 5, "root": true });
    assert_eq!(all(journal.clone()).await.1.matches("tick").count(), 5);
    let mut follow = journal.clone();
    follow["kind"] = json!("log");
    follow["follow"] = json!(true);
    let log = app.watch(&id, follow).unwrap();
    log.wait_for("tick").await;
    let before = log.said().matches("tick").count();
    let until = Instant::now() + Duration::from_secs(20);
    while log.said().matches("tick").count() <= before {
        assert!(Instant::now() < until, "the journal does not go on");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    app.core.stream_close(log.id);
    let errors =
        json!({ "what": "journal", "level": "error", "boot": true, "since": "1h", "root": true });
    let (exit, said) = all(errors).await;
    assert_eq!(exit, Some(0), "{said}");
    assert!(!said.contains("tick"), "{said}");
    let (exit, _) = all(json!({ "what": "kernel", "tail": 5, "root": true })).await;
    assert_eq!(exit, Some(0));

    let common = app.ok(&id, "logs", json!({ "do": "common" })).await;
    let nginx = common
        .as_array()
        .unwrap()
        .iter()
        .find(|file| file["path"] == "/var/log/nginx/access.log");
    assert_eq!(nginx.unwrap()["readable"], false, "{common}");

    // Everything into a file here, then the file there is emptied.
    let to = app.folder.path().join("ticker.log");
    app.ok(
        &id,
        "logs",
        json!({ "do": "save", "log": journal, "to": to }),
    )
    .await;
    assert!(
        std::fs::read_to_string(&to)
            .unwrap()
            .matches("tick")
            .count()
            > 5
    );
    app.ok(
        &id,
        "logs",
        json!({ "do": "empty", "path": "/srv/app/app.log" }),
    )
    .await;
    assert_eq!(root(&server, "stat -c '%s %U' /srv/app/app.log"), "0 vyron");
    let refused = app
        .on(
            &id,
            "logs",
            json!({ "do": "empty", "path": "/srv/app/private.log" }),
        )
        .await;
    assert_eq!(code(refused), "permission_denied");
}
