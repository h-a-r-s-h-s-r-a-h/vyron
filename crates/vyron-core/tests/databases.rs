//! Databases against real servers: finding, looking, backups, Adminer.
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests")]

mod common;

use std::process::Command;
use std::time::{Duration, Instant};

use common::App;
use serde_json::{Value, json};
use vyron_core::ErrorCode;
use vyron_core::core::{AdminerWindow, Event};
use vyron_testkit::{
    Database, SshServer, accounts, databases, docker_on_disk, file_of_image, require_rig,
};

fn root(server: &SshServer, script: &str) -> String {
    let output = server.exec_root(script).unwrap();
    assert!(output.success(), "{script}: {output:?}");
    output.stdout.trim().to_owned()
}

fn with_password(engine: &str, host: &str, port: u16) -> Value {
    json!({
        "id": "", "server": "", "name": engine, "engine": engine, "container": "",
        "host": host, "port": port,
        "login": { "kind": "password", "username": Database::USER, "password": Database::PASSWORD },
    })
}

async fn run(app: &App, id: &str, mut request: Value) -> (Option<i32>, String) {
    request["kind"] = json!("database");
    let run = app.watch(id, request).unwrap();
    let end = run.over().await;
    let error = end.error.map(|e| format!("{e:?}")).unwrap_or_default();
    (end.exit, format!("{}{error}", run.said()))
}

/// What the window of an Adminer shows of the test database. Nobody types a password there.
fn look_into(window: &AdminerWindow) -> String {
    let cookies: Vec<_> = window
        .cookies
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect();
    let output = Command::new("curl")
        .args(["-sSL", "--max-time", "20", "-b", &cookies.join("; ")])
        .arg(format!("{}&db={}", window.url, Database::NAME))
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// Opens Adminer, looks at a table, and closes it again.
async fn adminer(app: &App, id: &str, database: &Value) -> u16 {
    let request = json!({ "do": "open", "database": database });
    let window = app.ok(id, "databases", request).await;
    let number = window["id"].as_u64().unwrap();
    let window = app.core.adminer(id, number).unwrap();
    let url = &window.url;
    assert!(url.starts_with("http://127.0.0.1:"), "{url}");
    let known = format!("{url}{:?}{window:?}", window.cookies);
    for password in [Database::PASSWORD, accounts::VYRON.password] {
        assert!(!known.contains(password));
    }
    let page = look_into(&window);
    assert!(page.contains("things"), "{page}");
    url.trim_start_matches("http://127.0.0.1:")
        .split('/')
        .next()
        .unwrap()
        .parse()
        .unwrap()
}

/// Ports on which PHP listens on the server, as `address:port`.
fn listeners(server: &SshServer) -> Vec<String> {
    root(
        server,
        "for p in /proc/[0-9]*; do tr '\\0' ' ' <$p/cmdline 2>/dev/null | sed -n 's/^php -S \\([^ ]*\\) .*/\\1/p'; done",
    )
    .lines()
    .map(str::to_owned)
    .collect()
}

async fn until_gone(server: &SshServer) {
    let end = Instant::now() + Duration::from_secs(20);
    while !listeners(server).is_empty() {
        assert!(Instant::now() < end, "Adminer still runs");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

const TABLE: &str = "CREATE TABLE things (id int PRIMARY KEY, name varchar(50)); INSERT INTO things VALUES (1, 'it''s'), (2, 'größe');";

#[tokio::test(flavor = "multi_thread")]
async fn services_of_the_server() {
    require_rig!();
    let server = databases().unwrap();
    let app = App::new();
    let id = app.open(&server, accounts::VYRON).await;
    let area = async |request: Value| app.on(&id, "databases", request).await;
    root(
        &server,
        &format!(
            "printf %s \"{TABLE}\" > /tmp/t.sql; mariadb --default-character-set=utf8mb4 vyrondb < /tmp/t.sql; PGPASSWORD=vyron-db-pw psql -q -h 127.0.0.1 -U vyron vyrondb < /tmp/t.sql"
        ),
    );

    let list = area(json!({ "do": "list", "containers": false }))
        .await
        .unwrap();
    let engines: Vec<_> = list["found"]
        .as_array()
        .unwrap()
        .iter()
        .map(|found| {
            (
                found["engine"].as_str().unwrap(),
                found["port"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        engines,
        [("mysql", 3306), ("postgres", 5432), ("redis", 6379)]
    );

    for (engine, port) in [("mysql", 3306), ("postgres", 5432)] {
        let count = async || {
            root(
                &server,
                &if engine == "mysql" {
                    "mariadb --default-character-set=utf8mb4 -N vyrondb -e \"SELECT group_concat(name ORDER BY id) FROM things\" 2>&1 || true".to_owned()
                } else {
                    "PGPASSWORD=vyron-db-pw psql -At -h 127.0.0.1 -U vyron vyrondb -c \"SELECT string_agg(name, ',' ORDER BY id) FROM things\" 2>&1 || true".to_owned()
                },
            )
        };
        // Saved, so that the interface no longer has the password.
        let saved =
            area(json!({ "do": "save", "database": with_password(engine, "127.0.0.1", port) }))
                .await
                .unwrap();
        let list = area(json!({ "do": "list", "containers": false }))
            .await
            .unwrap();
        let shown = list["saved"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["id"] == saved)
            .unwrap()
            .clone();
        assert_eq!(shown["login"]["password"], true);

        let info = area(json!({ "do": "info", "database": shown }))
            .await
            .unwrap();
        assert!(info["connections"].as_u64().unwrap() >= 1, "{info}");
        assert!(info["most_connections"].as_u64().unwrap() > 10, "{info}");
        let sizes = info["databases"].as_array().unwrap();
        let own = sizes.iter().find(|d| d["name"] == Database::NAME).unwrap();
        assert!(own["bytes"].as_u64().unwrap() > 1000, "{info}");

        // The administrator of the server needs no password.
        let mut system = shown.clone();
        system["id"] = json!("");
        system["login"] = json!({ "kind": "system" });
        let all = area(json!({ "do": "info", "database": system }))
            .await
            .unwrap();
        assert!(
            all["databases"].as_array().unwrap().len() >= sizes.len(),
            "{all}"
        );

        let mut wrong = shown.clone();
        wrong["login"]["password"] = json!("wrong-password");
        let error = area(json!({ "do": "info", "database": wrong }))
            .await
            .unwrap_err();
        assert_eq!(error.code.to_string(), "auth_failed", "{error:?}");
        assert!(!format!("{error:?}").contains("wrong-password"));

        // Backup, change, restore: compressed and plain, with and without the administrator.
        let file = app.folder.path().join(format!("{engine}.sql.gz"));
        for (database, plain) in [(&shown, false), (&shown, true), (&system, false)] {
            let (exit, said) = run(
                &app,
                &id,
                json!({
                    "task": "backup", "database": database, "name": Database::NAME, "to": file,
                }),
            )
            .await;
            assert_eq!(exit, Some(0), "{said}");
            let mut from = file.clone();
            if plain {
                from = app.folder.path().join("plain.sql");
                let text = Command::new("gzip").arg("-dc").arg(&file).output().unwrap();
                assert!(String::from_utf8_lossy(&text.stdout).contains("größe"));
                std::fs::write(&from, text.stdout).unwrap();
            }
            root(
                &server,
                if engine == "mysql" {
                    "mariadb vyrondb -e 'DELETE FROM things'"
                } else {
                    "PGPASSWORD=vyron-db-pw psql -q -h 127.0.0.1 -U vyron vyrondb -c 'DELETE FROM things'"
                },
            );
            assert!(!count().await.contains("größe"));
            let (exit, said) = run(
                &app,
                &id,
                json!({
                    "task": "restore", "database": database, "name": Database::NAME, "from": from,
                }),
            )
            .await;
            assert_eq!(exit, Some(0), "{said}");
            assert_eq!(
                count().await,
                "it's,größe",
                "{engine}, plain: {plain}, {said}"
            );
        }

        // A damaged backup says so, and PostgreSQL stays as it was.
        let whole = std::fs::read(&file).unwrap();
        let cut = app.folder.path().join("cut.sql.gz");
        std::fs::write(&cut, &whole[..whole.len() / 2]).unwrap();
        let (exit, said) = run(
            &app,
            &id,
            json!({
                "task": "restore", "database": shown, "name": Database::NAME, "from": cut,
            }),
        )
        .await;
        assert!(exit != Some(0) && !said.contains("Restored"), "{said}");
        if engine == "postgres" {
            assert_eq!(count().await, "it's,größe");
        } else {
            run(
                &app,
                &id,
                json!({
                    "task": "restore", "database": shown, "name": Database::NAME, "from": file,
                }),
            )
            .await;
        }

        // A backup that fails leaves the older file alone.
        let (exit, said) = run(
            &app,
            &id,
            json!({
                "task": "backup", "database": shown, "name": "no_such_database", "to": file,
            }),
        )
        .await;
        assert_ne!(exit, Some(0), "{said}");
        assert_eq!(std::fs::read(&file).unwrap(), whole);

        // Adminer through PHP, from the file it would have downloaded.
        if engine == "mysql" {
            let page = file_of_image("adminer:6.3.4", "/var/www/html/adminer.php").unwrap();
            root(
                &server,
                "install -d -o vyron -g vyron /home/vyron/.cache /home/vyron/.cache/vyron /home/vyron/.cache/vyron/adminer-6.3.4",
            );
            let written = server
                .exec_as("vyron", &format!("cat > ~/.cache/vyron/adminer-6.3.4/index.php <<'ADMINER_END'\n{page}\nADMINER_END\ntruncate -s {} ~/.cache/vyron/adminer-6.3.4/index.php", page.len()))
                .unwrap();
            assert!(written.success(), "{written:?}");
        }
        // Without a saved login the one of the server is tried. First it does not fit.
        let mut nameless = shown.clone();
        nameless["id"] = json!("");
        nameless["login"] = json!({ "kind": "password", "username": "", "password": null });
        let refused = area(json!({ "do": "open", "database": nameless }))
            .await
            .unwrap_err();
        assert_eq!(refused.code, ErrorCode::AuthFailed, "{refused:?}");
        until_gone(&server).await;
        let (user, password) = (accounts::VYRON.name, accounts::VYRON.password);
        root(
            &server,
            &if engine == "mysql" {
                format!("mysql -e \"ALTER USER '{user}'@'127.0.0.1' IDENTIFIED BY '{password}'\"")
            } else {
                format!(
                    "cd /; runuser -u postgres -- psql -c \"ALTER ROLE {user} PASSWORD '{password}'\""
                )
            },
        );
        adminer(&app, &id, &nameless).await;
        // It fits, so it is remembered.
        let list = area(json!({ "do": "list", "containers": false }))
            .await
            .unwrap();
        let saved = list["saved"].as_array().unwrap();
        assert!(
            saved.iter().any(|one| one["engine"] == *engine
                && one["login"]
                    == json!({ "kind": "password", "username": user, "password": true })),
            "{list}"
        );
        let running = listeners(&server);
        assert_eq!(running.len(), 1, "{running:?}");
        assert!(running[0].starts_with("127.0.0.1:"), "{running:?}");
        let list = area(json!({ "do": "list", "containers": false }))
            .await
            .unwrap();
        let window = &list["open"][0];
        assert_eq!(window["title"], format!("{engine} on rig"));
        area(json!({ "do": "close", "id": window["id"] }))
            .await
            .unwrap();
        until_gone(&server).await;
    }

    // Nothing secret in the log of what was done.
    let log = app
        .app(json!({ "do": "activity", "server": id, "text": "", "before": null }))
        .await
        .unwrap()
        .to_string();
    assert!(log.contains("Back up a database"));
    assert!(!log.contains(Database::PASSWORD), "{log}");
    assert!(!log.contains(accounts::VYRON.password), "{log}");
}

#[tokio::test(flavor = "multi_thread")]
async fn databases_in_containers() {
    require_rig!();
    let server = docker_on_disk().unwrap();
    std::thread::scope(|scope| {
        for image in ["mysql:8.4", "postgres:18-alpine", "adminer:6.3.4"] {
            let server = &server;
            scope.spawn(move || server.load_image(image).unwrap());
        }
    });
    let (user, password, name) = (Database::USER, Database::PASSWORD, Database::NAME);
    root(
        &server,
        &format!(
            "docker run -d --name my -e MYSQL_RANDOM_ROOT_PASSWORD=1 -e MYSQL_USER={user} -e MYSQL_PASSWORD={password} -e MYSQL_DATABASE={name} mysql:8.4
             docker run -d --name pg -p 5432:5432 -e POSTGRES_USER={user} -e POSTGRES_PASSWORD={password} -e POSTGRES_DB={name} postgres:18-alpine
             printf %s \"{TABLE}\" > /tmp/t.sql
             n=0; until docker exec -i -e MYSQL_PWD={password} my mysql --protocol=tcp -h 127.0.0.1 -u {user} {name} < /tmp/t.sql >/dev/null 2>&1; do n=$((n+1)); [ $n -lt 600 ] || exit 1; sleep 0.2; done
             until docker exec -i pg psql -q -h 127.0.0.1 -U {user} {name} < /tmp/t.sql >/dev/null 2>&1; do n=$((n+1)); [ $n -lt 600 ] || exit 1; sleep 0.2; done"
        ),
    );
    let app = App::new();
    // Without a password the test keychain could not unlock it again.
    app.core.vault().set_password("test password").unwrap();
    let id = app.open(&server, accounts::VYRON).await;
    let list = app
        .ok(
            &id,
            "databases",
            json!({ "do": "list", "containers": true }),
        )
        .await;
    let found = list["found"].as_array().unwrap();
    let names: Vec<_> = found
        .iter()
        .map(|f| f["container"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["my", "pg"], "{list}");

    for found in found {
        let engine = found["engine"].as_str().unwrap();
        let mut database = with_password(engine, found["host"].as_str().unwrap(), 0);
        database["port"] = found["port"].clone();
        database["container"] = found["container"].clone();
        for login in [json!({ "kind": "container" }), database["login"].clone()] {
            let mut database = database.clone();
            database["login"] = login;
            let info = app
                .ok(
                    &id,
                    "databases",
                    json!({ "do": "info", "database": database }),
                )
                .await;
            assert!(info.to_string().contains(name), "{info}");
            let file = app.folder.path().join("c.sql.gz");
            let (exit, said) = run(
                &app,
                &id,
                json!({
                    "task": "backup", "database": database, "name": name, "to": file,
                }),
            )
            .await;
            assert_eq!(exit, Some(0), "{said}");
            let (exit, said) = run(
                &app,
                &id,
                json!({
                    "task": "restore", "database": database, "name": name, "from": file,
                }),
            )
            .await;
            assert_eq!(exit, Some(0), "{said}");
        }
        // With what the container was started with.
        database["login"] = json!({ "kind": "container" });
        adminer(&app, &id, &database).await;
        assert!(
            listeners(&server)
                .iter()
                .all(|address| address.starts_with("127.0.0.1:"))
        );
        let port = root(
            &server,
            "docker ps --filter label=vyron.adminer=1 --format '{{.Names}}'",
        );
        let port: u16 = port.trim_start_matches("vyron-adminer-").parse().unwrap();
        // From another machine nothing answers.
        let outside = Command::new("docker")
            .args(["exec", server.container_name(), "sh", "-c"])
            .arg(format!("nc -z -w 2 $(hostname -i | cut -d' ' -f1) {port}"))
            .status()
            .unwrap();
        assert!(!outside.success(), "Adminer is open to the network");
        app.core.lock();
        // Locking closes the window too.
        let end = Instant::now() + Duration::from_secs(20);
        while !app
            .events
            .lock()
            .unwrap()
            .iter()
            .any(|e| matches!(e, Event::AdminerClosed { .. }))
        {
            assert!(Instant::now() < end, "the window stayed open");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        app.events.lock().unwrap().clear();
        app.core.vault().unlock(Some("test password")).unwrap();
        until_gone(&server).await;
    }

    // One that an earlier VYRON left behind is stopped by the next connection.
    let mut database = with_password("postgres", found[1]["host"].as_str().unwrap(), 5432);
    database["container"] = json!("pg");
    adminer(&app, &id, &database).await;
    server.stop_sshd().unwrap();
    app.ok(&id, "server", json!({ "do": "disconnect" })).await;
    assert_eq!(listeners(&server).len(), 1);
    root(
        &server,
        "docker run -d --name vyron-adminer-1 --label vyron.adminer=1 adminer:6.3.4",
    );
    server.start_sshd().unwrap();
    app.connect(&id).await;
    let end = Instant::now() + Duration::from_secs(20);
    // Only its own: the other one may belong to a colleague.
    while root(
        &server,
        "docker ps --filter label=vyron.adminer=1 --format '{{.Names}}'",
    ) != "vyron-adminer-1"
    {
        assert!(Instant::now() < end, "it was not cleaned up");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_look_at_redis() {
    require_rig!();
    let server = databases().unwrap();
    root(
        &server,
        "REDISCLI_AUTH=vyron-db-pw redis-cli SET greeting hello",
    );
    let app = App::new();
    let id = app.open(&server, accounts::VYRON).await;
    let mut redis = with_password("redis", "127.0.0.1", 6379);
    redis["login"]["username"] = json!("default");
    let info = |database: &Value| json!({ "do": "info", "database": database, "root": false });
    let found = app.ok(&id, "databases", info(&redis)).await;
    assert!(!found["version"].as_str().unwrap().is_empty(), "{found}");
    assert_eq!(found["databases"][1]["name"], "db0, 1 keys", "{found}");
    assert!(found["databases"][0]["bytes"].as_u64().unwrap() > 0);
    redis["login"]["password"] = json!("wrong");
    let error = app.on(&id, "databases", info(&redis)).await;
    assert_eq!(common::code(error), "auth_failed");
}
