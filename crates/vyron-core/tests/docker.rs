//! Containers and stacks through the core, on a server with a Docker daemon of its own.
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests")]

mod common;

use std::time::{Duration, Instant};

use common::{App, code};
use serde_json::{Value, json};
use vyron_testkit::{SshServer, accounts, docker_server, require_rig};

const IMAGE: &str = "127.0.0.1:5000/base:1";

fn root(server: &SshServer, script: &str) -> String {
    server
        .exec_root(script)
        .unwrap()
        .into_stdout()
        .unwrap()
        .trim()
        .to_owned()
}

async fn list(app: &App, id: &str) -> Value {
    app.ok(id, "docker", json!({ "do": "list" })).await
}

fn named<'a>(list: &'a Value, name: &str) -> &'a Value {
    let all = list["containers"].as_array().unwrap();
    all.iter()
        .find(|container| container["name"] == name)
        .unwrap_or(&Value::Null)
}

async fn until(app: &App, id: &str, name: &str, is: impl Fn(&Value) -> bool) -> Value {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        let list = list(app, id).await;
        if is(named(&list, name)) {
            return list;
        }
        assert!(Instant::now() < end, "{name} in {list}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn containers_and_what_belongs_to_them() {
    require_rig!();
    let server = docker_server().unwrap();
    root(
        &server,
        &format!(
            "docker run -d --name web -p 127.0.0.1:8080:80 -v data:/data -e KEY=value {IMAGE} sh -c 'echo first; echo second >&2; exec sleep 1000'
             docker run -d --name loop --restart always {IMAGE} false
             docker network create back; docker volume create unused"
        ),
    );
    let app = App::new();
    let id = app.open(&server, accounts::VYRON).await;
    let docker = async |request: Value| app.on(&id, "docker", request).await;

    let list = until(&app, &id, "loop", |loops| {
        loops["restarts"].as_i64().unwrap_or(0) > 1
    })
    .await;
    let web = named(&list, "web");
    assert_eq!(
        (&web["state"], &web["image"]),
        (&json!("running"), &json!(IMAGE))
    );
    assert_eq!(
        web["ports"],
        json!([{ "inside": "80/tcp", "address": "127.0.0.1", "port": 8080 }])
    );
    assert_eq!(web["mounts"][0]["name"], "data");
    assert!(
        !list.to_string().contains("KEY"),
        "variables stay out of the list"
    );
    let web_id = web["id"].as_str().unwrap();

    let stats = docker(json!({ "do": "stats" })).await.unwrap();
    let load = stats
        .as_array()
        .unwrap()
        .iter()
        .find(|load| load["id"] == web_id)
        .unwrap();
    assert!(
        load["memory"].as_f64().unwrap() > 1000.0 && load["processes"] == 1,
        "{load}"
    );
    let top = docker(json!({ "do": "top", "id": "web" })).await.unwrap();
    assert!(
        top["rows"][0].as_array().unwrap().last().unwrap() == "sleep 1000",
        "{top}"
    );
    let inspect = docker(json!({ "do": "inspect", "kind": "container", "id": "web" }))
        .await
        .unwrap();
    assert_eq!(inspect["Config"]["Env"][0], "KEY=value");
    let images = docker(json!({ "do": "images" })).await.unwrap();
    assert_eq!(
        (&images[0]["tag"], &images[0]["id"]),
        (&json!("1"), &web["image_id"])
    );
    let usage = docker(json!({ "do": "usage" })).await.unwrap();
    assert!(usage[0]["size"].as_f64().unwrap() > 1e6, "{usage}");

    // Volumes and networks.
    for kind in ["volume", "network"] {
        docker(json!({ "do": "create", "kind": kind, "name": "made-here" }))
            .await
            .unwrap();
    }
    let volumes = docker(json!({ "do": "volumes" })).await.unwrap();
    let names: Vec<_> = volumes
        .as_array()
        .unwrap()
        .iter()
        .map(|volume| volume["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["data", "made-here", "unused"]);
    let networks = docker(json!({ "do": "networks" })).await.unwrap();
    let made = networks
        .as_array()
        .unwrap()
        .iter()
        .find(|network| network["name"] == "made-here")
        .unwrap();
    assert!(
        made["subnets"][0].as_str().unwrap().contains("/16"),
        "{made}"
    );
    docker(json!({ "do": "connect", "network": "made-here", "id": "web", "on": true }))
        .await
        .unwrap();
    let seen = until(&app, &id, "web", |web| {
        web["networks"].as_array().unwrap().len() == 2
    })
    .await;
    assert_eq!(
        named(&seen, "web")["networks"],
        json!(["bridge", "made-here"])
    );
    docker(json!({ "do": "connect", "network": "made-here", "id": "web", "on": false }))
        .await
        .unwrap();
    docker(json!({ "do": "remove", "kind": "network", "ids": ["made-here"] }))
        .await
        .unwrap();
    let used = docker(json!({ "do": "remove", "kind": "volume", "ids": ["data"] }))
        .await
        .unwrap_err();
    assert!(used.hint.unwrap().contains("still uses it"));
    let sizes = docker(json!({ "do": "volume_sizes" })).await.unwrap();
    assert_eq!(sizes.as_array().unwrap().len(), 3);

    // Actions, also on several at once.
    docker(json!({ "do": "update", "id": "web", "policy": "unless_stopped", "memory": 64, "cpus": 50 })).await.unwrap();
    let seen = until(&app, &id, "web", |web| {
        web["restart_policy"] == "unless-stopped"
    })
    .await;
    let web = named(&seen, "web");
    assert_eq!(
        (&web["memory_limit"], &web["cpu_limit"]),
        (&json!(67_108_864.0), &json!(0.5))
    );
    docker(json!({ "do": "act", "action": "pause", "ids": ["web"] }))
        .await
        .unwrap();
    until(&app, &id, "web", |web| web["state"] == "paused").await;
    docker(json!({ "do": "act", "action": "unpause", "ids": ["web"] }))
        .await
        .unwrap();
    docker(json!({ "do": "act", "action": "kill", "ids": ["web", "loop"] }))
        .await
        .unwrap();
    until(&app, &id, "web", |web| {
        web["state"] == "exited" && web["exit"] == 137
    })
    .await;
    docker(json!({ "do": "rename", "id": "web", "name": "site" }))
        .await
        .unwrap();
    docker(json!({ "do": "act", "action": "start", "ids": ["site"] }))
        .await
        .unwrap();
    until(&app, &id, "site", |site| site["state"] == "running").await;

    // Files in and out, with a name that is not friendly.
    let odd = "/home/vyron/a 'b' $(touch hacked)";
    app.ok(&id, "files", json!({ "do": "create_folder", "path": odd }))
        .await;
    docker(json!({ "do": "copy", "id": "site", "inside": "/etc/hostname", "outside": odd, "out": true })).await.unwrap();
    docker(json!({ "do": "copy", "id": "site", "inside": "/data", "outside": odd, "out": false }))
        .await
        .unwrap();
    assert_eq!(
        root(&server, "docker exec site ls /data/; ls /home/vyron"),
        "a 'b' $(touch hacked)\na 'b' $(touch hacked)"
    );

    // Logs: the end of them, all of them in a file, and while they grow.
    let logs = app
        .watch(
            &id,
            json!({ "kind": "docker", "what": "logs", "id": "site", "tail": 1 }),
        )
        .unwrap();
    assert_eq!(logs.over().await.exit, Some(0));
    assert_eq!(logs.said().lines().count(), 1);
    let file = app.folder.path().join("site.log");
    for (range, lines) in [
        (json!({ "since": "1h" }), true),
        (json!({ "until": "1h" }), false),
    ] {
        let mut request =
            json!({ "kind": "docker", "what": "logs", "id": "site", "follow": false });
        request
            .as_object_mut()
            .unwrap()
            .extend(range.as_object().unwrap().clone());
        let log = app.watch(&id, request).unwrap();
        assert_eq!(log.over().await.exit, Some(0));
        assert_eq!(!log.said().is_empty(), lines, "{range}: {}", log.said());
    }
    let size = docker(json!({ "do": "save_logs", "id": "site", "to": file }))
        .await
        .unwrap();
    let saved = std::fs::read_to_string(&file).unwrap();
    assert_eq!(size, saved.len());
    assert!(
        saved.contains("Z first\n") && saved.contains("Z second\n"),
        "{saved}"
    );
    root(
        &server,
        &format!(
            "docker run -d --name clock {IMAGE} sh -c 'while :; do echo tick; sleep 0.2; done'"
        ),
    );
    let logs = app.watch(&id, json!({ "kind": "docker", "what": "logs", "id": "clock", "follow": true, "tail": 0, "timestamps": true })).unwrap();
    logs.wait_for("Z tick").await;
    app.core.stream_close(logs.id);
    logs.over().await;
    let end = Instant::now() + Duration::from_secs(10);
    while !root(&server, "pgrep -f 'docker logs' || true").is_empty() {
        assert!(Instant::now() < end, "still following");
        std::thread::sleep(Duration::from_millis(50));
    }
    let events = app
        .watch(&id, json!({ "kind": "docker", "what": "events" }))
        .unwrap();
    events.wait_for("container kill").await;
    app.core.stream_close(events.id);

    // A shell.
    let shell = app
        .watch(
            &id,
            json!({ "kind": "container_shell", "id": "site", "columns": 90, "rows": 30 }),
        )
        .unwrap();
    app.core
        .stream_input(
            shell.id,
            b"echo \"in $(stty size) $(ls /data)\"; exit 3\r".to_vec(),
        )
        .unwrap();
    assert_eq!(shell.over().await.exit, Some(3), "{}", shell.said());
    assert!(shell.said().contains("in 30 90 a 'b'"), "{}", shell.said());

    // Removing and cleaning up.
    let refused = docker(json!({ "do": "remove", "kind": "container", "ids": ["site"] })).await;
    assert_eq!(refused.unwrap_err().code.to_string(), "remote");
    docker(json!({ "do": "remove", "kind": "container", "ids": ["site", "clock", "loop"], "force": true })).await.unwrap();
    docker(json!({ "do": "prune", "what": "images", "hours": 100 }))
        .await
        .unwrap();
    assert!(root(&server, "docker image ls -q").lines().count() == 1);
    for what in [
        "dangling",
        "containers",
        "networks",
        "build_cache",
        "system",
        "volumes",
        "images",
    ] {
        let freed = docker(json!({ "do": "prune", "what": what }))
            .await
            .unwrap();
        assert!(freed.is_number() || what == "networks", "{what}: {freed}");
    }
    assert_eq!(
        root(
            &server,
            "docker volume ls -q; docker ps -aq; docker image ls -q; docker network ls -q -f name=back"
        ),
        ""
    );

    // A pull with its output, and one that cannot work.
    let pull = app
        .watch(
            &id,
            json!({ "kind": "docker", "what": "pull", "image": IMAGE }),
        )
        .unwrap();
    assert_eq!(pull.over().await.exit, Some(0), "{}", pull.said());
    let pull = app
        .watch(
            &id,
            json!({ "kind": "docker", "what": "pull", "image": "127.0.0.1:5000/none" }),
        )
        .unwrap();
    assert_eq!(pull.over().await.exit, Some(1));

    // Names that would be options or commands never reach the server.
    for request in [
        json!({ "do": "act", "action": "stop", "ids": ["--all"] }),
        json!({ "do": "remove", "kind": "image", "ids": ["$(reboot)"] }),
        json!({ "do": "rename", "id": "a1", "name": "b c" }),
        json!({ "do": "create", "kind": "volume", "name": "-x" }),
    ] {
        assert_eq!(code(docker(request).await), "invalid_input");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn stacks() {
    require_rig!();
    let server = docker_server().unwrap();
    let compose = format!(
        "services:\n  web:\n    image: {IMAGE}\n    stop_signal: SIGKILL\n    command: [sh, -c, 'echo web is here; exec sleep 1000']\n    volumes: ['data:/data']\n  once:\n    image: {IMAGE}\n    command: ['true']\n  built:\n    build: .\n    stop_signal: SIGKILL\n    command: [sleep, '1000']\nvolumes:\n  data: {{}}\n"
    );
    let folder = "/home/vyron/my shop";
    server
        .exec_as(
            "vyron",
            &format!("mkdir '{folder}'; cd '{folder}'; cat > compose.yaml <<'E'\n{compose}E\nprintf 'FROM {IMAGE}\\nRUN echo built > /made\\n' > Dockerfile"),
        )
        .unwrap()
        .into_stdout()
        .unwrap();
    let app = App::new();
    let id = app.open(&server, accounts::VYRON).await;
    let found = app.ok(&id, "docker", json!({ "do": "find_stacks" })).await;
    let file = format!("{folder}/compose.yaml");
    assert_eq!(found, json!([file]));

    let check = async |text: &str| {
        app.ok(
            &id,
            "docker",
            json!({ "do": "validate", "path": file, "text": text }),
        )
        .await
    };
    assert_eq!(check(&compose).await, Value::Null);
    let wrong = check("services:\n  web:\n    imag: x\n").await;
    assert!(wrong.as_str().unwrap().contains("imag"), "{wrong}");

    let run = async |stack: &Value, task: &str, services: Value| {
        let request = json!({ "kind": "docker", "what": "stack", "stack": stack, "task": task, "services": services });
        let run = app.watch(&id, request).unwrap();
        let end = run.over().await;
        assert_eq!(end.exit, Some(0), "{task}: {}", run.said());
        run.said()
    };
    run(&json!({ "files": [file] }), "up", json!([])).await;
    let list = until(&app, &id, "myshop-once-1", |once| once["state"] == "exited").await;
    let stack = list["stacks"][0].clone();
    assert_eq!(
        (&stack["name"], &stack["folder"]),
        (&json!("myshop"), &json!(folder))
    );
    // `once` has done its work, so all is well.
    assert_eq!(stack["state"], "running", "{list}");

    let first = named(&list, "myshop-web-1")["id"].clone();
    let built = named(&list, "myshop-built-1")["id"].clone();
    run(&stack, "recreate", json!(["web"])).await;
    let list = self::list(&app, &id).await;
    assert_ne!(named(&list, "myshop-web-1")["id"], first);
    assert_eq!(named(&list, "myshop-built-1")["id"], built);
    let (text, ()) = tokio::join!(run(&stack, "logs", json!(["web"])), async {});
    assert!(
        text.contains("web is here") && !text.contains("built"),
        "{text}"
    );
    run(&stack, "restart", json!(["web"])).await;
    run(&stack, "rebuild", json!([])).await;
    run(&stack, "pull", json!(["web"])).await;
    run(&stack, "update", json!(["web"])).await;

    app.ok(
        &id,
        "docker",
        json!({ "do": "act", "action": "stop", "ids": ["myshop-web-1"] }),
    )
    .await;
    let list = until(&app, &id, "myshop-web-1", |web| web["state"] == "exited").await;
    assert_eq!(list["stacks"][0]["state"], "partly");
    run(&stack, "stop", json!([])).await;
    assert_eq!(self::list(&app, &id).await["stacks"][0]["state"], "stopped");
    run(&stack, "down", json!([])).await;
    assert_eq!(root(&server, "docker volume ls -q"), "myshop_data");
    run(&stack, "up", json!([])).await;
    run(&stack, "down_with_volumes", json!([])).await;
    assert_eq!(root(&server, "docker volume ls -q; docker ps -aq"), "");
}

#[tokio::test(flavor = "multi_thread")]
async fn sudo_read_only_and_podman() {
    require_rig!();
    let server = docker_server().unwrap();
    let app = App::new();
    // This user is not in the group `docker`.
    let id = app.open(&server, accounts::DEPLOY).await;
    let refused = app
        .on(&id, "docker", json!({ "do": "list" }))
        .await
        .unwrap_err();
    assert_eq!(refused.code.to_string(), "permission_denied", "{refused:?}");
    root(
        &server,
        &format!("docker run -d --name web {IMAGE} sleep 1000"),
    );
    let list = app
        .ok(&id, "docker", json!({ "do": "list", "root": true }))
        .await;
    assert_eq!(named(&list, "web")["state"], "running");
    let shell =
        json!({ "kind": "container_shell", "id": "web", "root": true, "columns": 80, "rows": 24 });
    let shell = app.watch(&id, shell).unwrap();
    app.core
        .stream_input(shell.id, b"exit 4\r".to_vec())
        .unwrap();
    assert_eq!(shell.over().await.exit, Some(4), "{}", shell.said());

    // Podman, which has the same commands and slightly different answers.
    root(
        &server,
        "podman import -q -c 'CMD [\"sh\"]' /rig/base.tar base:1 && podman run -d --name pod -p 127.0.0.1:9000:80 -v v1:/data base:1 sh -c 'echo hello pod; exec sleep 1000'",
    );
    let podman = async |mut request: Value| {
        request["podman"] = json!(true);
        request["root"] = json!(true);
        app.ok(&id, "docker", request).await
    };
    let list = podman(json!({ "do": "list" })).await;
    let pod = named(&list, "pod");
    assert_eq!(
        (&pod["state"], &pod["ports"][0]["port"]),
        (&json!("running"), &json!(9000)),
        "{list}"
    );
    assert_eq!(pod["mounts"][0]["name"], "v1");
    let stats = podman(json!({ "do": "stats" })).await;
    assert_eq!(stats[0]["id"], pod["id"]);
    assert_eq!(
        podman(json!({ "do": "images" })).await[0]["id"],
        pod["image_id"]
    );
    assert_eq!(
        podman(json!({ "do": "networks" })).await[0]["name"],
        "podman"
    );
    assert_eq!(podman(json!({ "do": "volumes" })).await[0]["name"], "v1");
    assert_eq!(podman(json!({ "do": "usage" })).await[0]["total"], 1);
    let logs =
        json!({ "kind": "docker", "what": "logs", "id": "pod", "podman": true, "root": true });
    let logs = app.watch(&id, logs).unwrap();
    logs.over().await;
    assert!(logs.said().contains("hello pod"), "{}", logs.said());
    podman(json!({ "do": "remove", "kind": "container", "ids": ["pod"], "force": true })).await;
    podman(json!({ "do": "prune", "what": "volumes" })).await;
    assert_eq!(root(&server, "podman ps -aq; podman volume ls -q"), "");

    // On a read-only server one can look, but not touch.
    let safe = app
        .save(&server, accounts::VYRON, json!({ "read_only": true }))
        .await;
    app.connect(&safe).await;
    let list = self::list(&app, &safe).await;
    assert_eq!(named(&list, "web")["state"], "running");
    let logs = app
        .watch(
            &safe,
            json!({ "kind": "docker", "what": "logs", "id": "web" }),
        )
        .unwrap();
    assert_eq!(logs.over().await.exit, Some(0));
    let stop = json!({ "do": "act", "action": "stop", "ids": ["web"] });
    assert_eq!(
        code(app.on(&safe, "docker", stop).await),
        "server_read_only"
    );
    let pull = app.watch(
        &safe,
        json!({ "kind": "docker", "what": "pull", "image": IMAGE }),
    );
    assert_eq!(pull.err().unwrap().code.to_string(), "server_read_only");
}
