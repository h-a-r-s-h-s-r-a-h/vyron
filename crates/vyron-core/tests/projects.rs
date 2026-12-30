//! Projects through the core: commands, deploys, history, going back.
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests")]

mod common;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::{App, code};
use serde_json::{Value, json};
use vyron_core::core::{End, StreamMessage};
use vyron_testkit::{SshServer, accounts, alpine, debian, require_rig};

/// A run that is watched.
struct Watched {
    id: u64,
    text: Arc<Mutex<Vec<u8>>>,
    end: Arc<Mutex<Option<End>>>,
}

fn start(app: &App, server: &str, mut request: Value) -> vyron_core::Result<Watched> {
    request["kind"] = json!("project");
    request["columns"] = json!(80);
    request["rows"] = json!(24);
    let text = Arc::new(Mutex::new(Vec::new()));
    let end = Arc::new(Mutex::new(None));
    let (to_text, to_end) = (text.clone(), end.clone());
    let id = app
        .core
        .open_stream(server, request, move |message| match message {
            StreamMessage::Output(bytes) => to_text.lock().unwrap().extend(bytes),
            StreamMessage::End(end) => *to_end.lock().unwrap() = Some(end),
        })?;
    Ok(Watched { id, text, end })
}

impl Watched {
    fn said(&self) -> String {
        String::from_utf8_lossy(&self.text.lock().unwrap()).into_owned()
    }

    async fn wait_for(&self, text: &str) {
        let until = Instant::now() + Duration::from_secs(20);
        while !self.said().contains(text) {
            assert!(Instant::now() < until, "no {text} in {}", self.said());
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    async fn over(&self) -> End {
        let until = Instant::now() + Duration::from_secs(60);
        loop {
            if let Some(end) = self.end.lock().unwrap().clone() {
                return end;
            }
            assert!(Instant::now() < until, "still running: {}", self.said());
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
}

fn on(server: &SshServer, script: &str) -> String {
    let script = format!("cd ~; {script}");
    server
        .exec_as(accounts::VYRON.name, &script)
        .unwrap()
        .into_stdout()
        .unwrap()
        .trim()
        .to_owned()
}

fn command(id: &str, script: &str) -> Value {
    json!({ "id": id, "name": id, "script": script })
}

async fn save(app: &App, server: &str, commands: Value, pipeline: Value, extra: Value) -> String {
    let mut project = json!({ "id": "", "name": "shop", "server": server,
        "path": "/home/vyron/shop", "commands": commands, "restart": "restart", "pipeline": pipeline });
    for (name, value) in extra.as_object().unwrap() {
        project[name] = value.clone();
    }
    let id = app
        .app(json!({ "do": "save_project", "project": project }))
        .await
        .unwrap();
    id.as_str().unwrap().to_owned()
}

/// A repository that pulls from another folder of the same server.
fn repository(server: &SshServer) {
    on(
        server,
        "git config --global user.name T; git config --global user.email t@example.com; git config --global init.defaultBranch main
git init -q origin; cd origin; echo one > version; git add .; git commit -qm one; cd; git clone -q origin shop",
    );
}

fn commit(server: &SshServer, text: &str) -> String {
    on(
        server,
        &format!("cd origin; echo {text} > version; git commit -qam {text}; git rev-parse HEAD"),
    )
}

fn states(run: &Value) -> Vec<&str> {
    let steps = run["steps"].as_array().unwrap();
    steps.iter().map(|s| s["state"].as_str().unwrap()).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn deploys_stop_at_a_failure_and_can_be_taken_back() {
    require_rig!();
    for server in [debian().unwrap(), alpine().unwrap()] {
        repository(&server);
        let app = App::new();
        let id = app.open(&server, accounts::VYRON).await;
        let project = save(
            &app,
            &id,
            json!([
                command("build", "cp version built; test ! -e ../broken"),
                command("optional", "exit 4"),
                command("restart", "echo restarted >> ../restarts"),
            ]),
            json!([
                { "kind": "pull" },
                { "kind": "command", "id": "build" },
                { "kind": "command", "id": "optional", "may_fail": true },
                { "kind": "command", "id": "restart" },
            ]),
            json!({ "branch": "main" }),
        )
        .await;
        let first = on(&server, "git -C shop rev-parse HEAD");
        let second = commit(&server, "two");
        let deploy = json!({ "project": project, "do": "deploy" });
        let runs = json!({ "do": "runs", "project": project });

        let run = start(&app, &id, deploy.clone()).unwrap();
        assert_eq!(run.over().await.exit, Some(0), "{}", run.said());
        assert_eq!(on(&server, "cat shop/built"), "two");
        let history = app.ok(&id, "projects", runs.clone()).await;
        let last = &history["runs"][0];
        assert_eq!(states(last), ["done", "done", "warned", "done"]);
        assert_eq!(
            (last["before"].as_str(), last["after"].as_str()),
            (Some(&*first), Some(&*second))
        );
        assert_eq!(
            (last["state"].as_str(), last["user"].as_str()),
            (Some("done"), Some("vyron"))
        );
        assert_eq!(history["rollback"], json!(first));

        // A failing step: the ones after it never run.
        let third = commit(&server, "three");
        on(&server, "touch broken");
        let run = start(&app, &id, deploy.clone()).unwrap();
        assert_eq!(run.over().await.exit, Some(1));
        let history = app.ok(&id, "projects", runs.clone()).await;
        let failed = &history["runs"][0];
        assert_eq!(states(failed), ["done", "failed", "waiting", "waiting"]);
        assert_eq!(failed["steps"][1]["exit"], 1);
        assert_eq!(on(&server, "wc -l < restarts"), "1");
        on(&server, "rm broken");
        let run = start(&app, &id, deploy.clone()).unwrap();
        assert_eq!(run.over().await.exit, Some(0), "{}", run.said());

        // Back to the version of the first deploy, with the steps after the pull.
        let good = history["runs"][1]["id"].as_i64().unwrap();
        let run = start(
            &app,
            &id,
            json!({ "project": project, "do": "rollback", "run": good }),
        )
        .unwrap();
        assert_eq!(run.over().await.exit, Some(0), "{}", run.said());
        assert_eq!(
            on(&server, "cat shop/built; git -C shop rev-parse HEAD"),
            format!("two\n{second}")
        );
        assert_eq!(on(&server, "git -C shop symbolic-ref --short HEAD"), "main");
        // Without a run: before the deploy that brought this version.
        let run = start(&app, &id, json!({ "project": project, "do": "rollback" })).unwrap();
        assert_eq!(run.over().await.exit, Some(0), "{}", run.said());
        assert_eq!(on(&server, "git -C shop rev-parse HEAD"), first);
        // The next deploy brings the newest version again.
        let run = start(&app, &id, deploy.clone()).unwrap();
        assert_eq!(run.over().await.exit, Some(0), "{}", run.said());
        assert_eq!(on(&server, "git -C shop rev-parse HEAD"), third);

        // Another branch than the one that is meant.
        on(&server, "git -C shop checkout -q -b other");
        let run = start(&app, &id, deploy).unwrap();
        let end = run.over().await;
        assert!(end.error.unwrap().message.contains("other"));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn commands_use_the_login_shell_take_input_and_stop() {
    require_rig!();
    let server = debian().unwrap();
    on(&server, "mkdir -p shop/sub");
    let app = App::new();
    let id = app.open(&server, accounts::VYRON).await;
    let mut folder = command("folder", "pwd");
    folder["folder"] = json!("sub");
    let mut slow = command("slow", "sleep 60");
    slow["timeout_seconds"] = json!(1);
    let mut log = command("log", "echo following; sleep 1000");
    log["follow"] = json!(true);
    let project = save(
        &app,
        &id,
        json!([
            command("restart", "vmtool"),
            command("ask", "echo sure?; read -r answer; echo \"got $answer and vyron-test-pw\""),
            command("long", "cat > run.sh <<'S'\ntrap 'echo stopped > ../stopped; exit 9' INT\necho started\nwhile :; do sleep 0.1; done\nS\nsh run.sh"),
            folder,
            slow,
            log,
        ]),
        json!([]),
        json!({}),
    )
    .await;
    let run = |what: &str| {
        start(
            &app,
            &id,
            json!({ "project": project, "do": "command", "id": what }),
        )
    };

    let tool = run("restart").unwrap();
    assert_eq!(tool.over().await.exit, Some(0), "{}", tool.said());
    assert!(tool.said().contains("vmtool 1.2.3"));

    let ask = run("ask").unwrap();
    // What is typed while no command runs is dropped: it could answer the wrong question.
    ask.wait_for("sure?").await;
    app.core.stream_input(ask.id, b"yes\n".to_vec()).unwrap();
    ask.over().await;
    assert!(ask.said().contains("got yes"), "{}", ask.said());

    let place = run("folder").unwrap();
    place.over().await;
    assert!(place.said().contains("/home/vyron/shop/sub"));

    let slow = run("slow").unwrap();
    assert_eq!(slow.over().await.error.unwrap().code.as_str(), "timeout");

    // One run at a time; following a log is none.
    let long = run("long").unwrap();
    long.wait_for("started").await;
    assert_eq!(run("restart").err().unwrap().code.as_str(), "busy");
    let log = run("log").unwrap();
    log.wait_for("following").await;
    app.core.stream_close(log.id);
    log.over().await;
    app.core.stream_close(long.id);
    assert_eq!(long.over().await.error.unwrap().code.as_str(), "cancelled");
    assert_eq!(on(&server, "cat stopped"), "stopped");
    assert!(run("restart").is_ok(), "the project is free again");

    let history = app
        .ok(&id, "projects", json!({ "do": "runs", "project": project }))
        .await;
    let runs = history["runs"].as_array().unwrap();
    assert!(runs.iter().all(|run| run["title"] != "log"));
    let entry = |title: &str| runs.iter().find(|run| run["title"] == title).unwrap();
    assert_eq!(entry("long")["state"], "cancelled");
    // Kept output is redacted: this text is the password of the login.
    let output = app
        .ok(
            &id,
            "projects",
            json!({ "do": "run_output", "project": project, "id": entry("ask")["id"] }),
        )
        .await;
    let output = output[0].as_str().unwrap();
    assert!(output.contains("got yes"), "{output}");
    assert!(!output.contains(accounts::VYRON.password), "{output}");
    app.ok(
        &id,
        "projects",
        json!({ "do": "clear_runs", "project": project }),
    )
    .await;
    let gone = json!({ "do": "run_output", "project": project, "id": entry("ask")["id"] });
    assert_eq!(app.ok(&id, "projects", gone).await, json!(null));
}

#[tokio::test(flavor = "multi_thread")]
async fn health_env_and_detection() {
    require_rig!();
    for server in [debian().unwrap(), alpine().unwrap()] {
        on(
            &server,
            "mkdir -p shop/venv/bin; cd shop; touch manage.py requirements.txt venv/bin/python
printf 'A=1\\nB=secretvalue\\n' > .env; printf 'A=\\nC=\\n' > .env.example
cat > serve.sh <<'S'\nread -r line; printf 'HTTP/1.0 200 OK\\r\\n\\r\\nshop is fine'\nS",
        );
        let app = App::new();
        let id = app.open(&server, accounts::VYRON).await;
        let found = app
            .ok(
                &id,
                "projects",
                json!({ "do": "detect", "path": "/home/vyron/shop" }),
            )
            .await;
        assert_eq!(found[0]["stack"], "Django", "{found}");
        assert_eq!(found[0]["project"]["name"], "shop");

        // Nothing listens on this port.
        let health = json!({ "url": "http://127.0.0.1:9/", "attempts": 2, "timeout_seconds": 2 });
        let project = save(
            &app,
            &id,
            json!([command("restart", "true")]),
            json!([{ "kind": "command", "id": "restart" }, { "kind": "health" }]),
            json!({ "health": health, "env_files": [".env"] }),
        )
        .await;
        let run = start(&app, &id, json!({ "project": project, "do": "deploy" })).unwrap();
        let error = run.over().await.error.unwrap();
        assert!(error.message.contains("health check failed"), "{error:?}");
        assert!(run.said().contains("Attempt 2 of 2"), "{}", run.said());

        let env = app
            .ok(
                &id,
                "projects",
                json!({ "do": "check_env", "project": project }),
            )
            .await;
        assert_eq!(
            (&env["missing"], &env["extra"]),
            (&json!(["C"]), &json!(["B"]))
        );
        assert!(!env.to_string().contains("secretvalue"));

        // Other servers do not know this project.
        let other = app
            .save(&server, accounts::VYRON, json!({ "name": "two" }))
            .await;
        let runs = json!({ "do": "runs", "project": project });
        assert_eq!(code(app.on(&other, "projects", runs).await), "not_found");
        app.app(json!({ "do": "delete_project", "id": project }))
            .await
            .unwrap();
        let left = app.app(json!({ "do": "overview" })).await.unwrap();
        assert_eq!(left["projects"], json!([]));
    }
}
