//! Live values, spikes, programs and ports through the core.
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests")]

mod common;

use std::time::{Duration, Instant};

use common::{App, code};
use serde_json::{Value, json};
use vyron_core::core::Event;
use vyron_testkit::{SshServer, accounts, alpine, debian, require_rig};

fn on(server: &SshServer, script: &str) -> String {
    server
        .exec_as(accounts::VYRON.name, script)
        .unwrap()
        .into_stdout()
        .unwrap()
        .trim()
        .to_owned()
}

fn close(ours: &Value, theirs: &str, part: f64) {
    let (ours, theirs) = (ours.as_f64().unwrap(), theirs.parse::<f64>().unwrap());
    assert!(
        (ours - theirs).abs() <= theirs * part + 1.0,
        "{ours} and {theirs}"
    );
}

async fn numbers_match(server: &SshServer) {
    let app = App::new();
    let id = app.open(server, accounts::VYRON).await;
    let sample = app.ok(&id, "metrics", json!({ "do": "sample" })).await;
    let free = on(
        server,
        "free -k | awk '/^Mem/ { print $2 * 1024, $NF * 1024 }'",
    );
    let (total, available) = free.split_once(' ').unwrap();
    close(&sample["memory"]["total"], total, 0.0);
    close(&sample["memory"]["available"], available, 0.05);
    let df = on(
        server,
        "df -P -k / | awk 'NR == 2 { print $2 * 1024, $3 * 1024, $5 + 0 }'",
    );
    let df: Vec<&str> = df.split(' ').collect();
    let root = &sample["mounts"][0];
    assert_eq!(root["path"], "/");
    close(&root["size"], df[0], 0.0);
    close(&root["used"], df[1], 0.01);
    close(&root["percent"], df[2], 0.0);
    let total = sample["cpu"]["total"].as_f64().unwrap();
    assert!((0.0..=100.0).contains(&total));
    assert_eq!(
        sample["cpu"]["cores"].as_array().unwrap().len().to_string(),
        on(server, "grep -c ^processor /proc/cpuinfo")
    );
    tokio::time::sleep(Duration::from_millis(250)).await;
    app.ok(&id, "metrics", json!({ "do": "sample" })).await;
    let history = app.ok(&id, "metrics", json!({ "do": "history" })).await;
    assert_eq!(history["points"].as_array().unwrap().len(), 2);
    let facts = app.ok(&id, "metrics", json!({ "do": "facts" })).await;
    assert!(
        !facts["addresses"].as_array().unwrap().is_empty(),
        "{facts}"
    );

    // A program that keeps one processor busy, and one that listens.
    on(
        server,
        "nohup sh -c 'while :; do :; done' busy-loop >/dev/null 2>&1 &",
    );
    let mut busy = Value::Null;
    let until = Instant::now() + Duration::from_secs(20);
    while busy["cpu"].as_f64().unwrap_or(0.0) < 20.0 {
        assert!(Instant::now() < until, "{busy}");
        let list = app.ok(&id, "processes", json!({ "do": "list" })).await;
        let list = list.as_array().unwrap();
        let found = list
            .iter()
            .find(|process| process["command"].as_str().unwrap().contains("busy-loop"));
        busy = found.unwrap().clone();
        assert!(list.iter().any(|process| process["own"] == true));
    }
    assert_eq!(busy["user"], "vyron");
    let (pid, start) = (&busy["pid"], &busy["start"]);
    let detail = app
        .ok(
            &id,
            "processes",
            json!({ "do": "detail", "pid": pid, "root": false }),
        )
        .await;
    assert!(
        detail["program"].as_str().unwrap().contains("bin"),
        "{detail}"
    );
    assert!(detail["open_files"].as_u64().unwrap() > 0);
    assert!(
        detail["environment"]
            .as_array()
            .unwrap()
            .iter()
            .all(|name| !name.as_str().unwrap().contains('='))
    );

    let renice = json!({ "do": "renice", "pid": pid, "start": start, "nice": 15, "root": false });
    app.ok(&id, "processes", renice).await;
    let signal = |start: Value| json!({ "do": "signal", "pid": pid, "start": start, "signal": "kill", "root": false });
    let other = json!(start.as_u64().unwrap() + 1);
    assert_eq!(
        code(app.on(&id, "processes", signal(other)).await),
        "not_found"
    );
    let list = app.ok(&id, "processes", json!({ "do": "list" })).await;
    let still = list
        .as_array()
        .unwrap()
        .iter()
        .find(|process| process["pid"] == *pid)
        .unwrap();
    assert_eq!(still["nice"], 15);
    app.ok(&id, "processes", signal(start.clone())).await;
    assert_eq!(
        code(app.on(&id, "processes", signal(start.clone())).await),
        "not_found"
    );

    // Its own connection is safe, also from root.
    let own = list.as_array().unwrap().iter().filter(|process| {
        process["own"] == true && process["name"].as_str().unwrap().contains("sshd")
    });
    let mut tried = 0;
    for process in own.filter(|process| process["pid"] != 1) {
        let request = json!({ "do": "signal", "pid": process["pid"], "start": process["start"], "signal": "kill", "root": true });
        assert_eq!(
            code(app.on(&id, "processes", request).await),
            "invalid_input",
            "{process}"
        );
        tried += 1;
    }
    assert!(tried > 0);

    let ports = app
        .ok(&id, "processes", json!({ "do": "ports", "root": true }))
        .await;
    let ssh = ports
        .as_array()
        .unwrap()
        .iter()
        .find(|port| port["port"] == 22)
        .unwrap();
    assert!(
        ssh["listeners"][0]["name"]
            .as_str()
            .unwrap()
            .contains("sshd"),
        "{ssh}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn values_programs_and_ports_on_debian() {
    require_rig!();
    numbers_match(&debian().unwrap()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn values_programs_and_ports_on_alpine() {
    require_rig!();
    numbers_match(&alpine().unwrap()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_spike_is_kept_with_what_ran() {
    require_rig!();
    let server = debian().unwrap();
    let app = App::new();
    let id = app.open(&server, accounts::VYRON).await;
    let rule = |on: bool| {
        app.core
            .vault()
            .update(|data| {
                // A busy computer would raise the others too.
                for other in &mut data.settings.alerts {
                    other.on = false;
                }
                let rule = &mut data.settings.alerts[1];
                (rule.on, rule.warn, rule.clear) = (on, 1, 0);
                Ok(())
            })
            .unwrap();
    };
    rule(true);
    on(
        &server,
        &format!(
            "nohup sh -c 'sleep 60; :' {} >/dev/null 2>&1 &",
            accounts::VYRON.password
        ),
    );
    for _ in 0..3 {
        tokio::time::sleep(Duration::from_millis(250)).await;
        assert!(
            app.ok(&id, "metrics", json!({ "do": "spikes" }))
                .await
                .as_array()
                .unwrap()
                .is_empty()
        );
        app.ok(&id, "metrics", json!({ "do": "sample" })).await;
    }
    let spikes = app.ok(&id, "metrics", json!({ "do": "spikes" })).await;
    let spike = &spikes[0];
    assert_eq!(
        (&spike["metric"], &spike["seconds"]),
        (&json!("memory"), &Value::Null)
    );
    let until = Instant::now() + Duration::from_secs(20);
    let detail = loop {
        let detail = app
            .ok(&id, "metrics", json!({ "do": "spike", "id": spike["id"] }))
            .await;
        if !detail.is_null() {
            break detail;
        }
        assert!(Instant::now() < until);
        tokio::time::sleep(Duration::from_millis(20)).await;
    };
    assert!(!detail["processes"].as_array().unwrap().is_empty());
    assert!(
        !detail.to_string().contains(accounts::VYRON.password),
        "{detail}"
    );
    let command = detail["processes"][0]["command"].as_str().unwrap();
    let raw = std::fs::read(app.folder.path().join("history.sqlite")).unwrap();
    assert!(
        !String::from_utf8_lossy(&raw).contains(command),
        "encrypted"
    );
    rule(false);
    tokio::time::sleep(Duration::from_millis(250)).await;
    app.ok(&id, "metrics", json!({ "do": "sample" })).await;
    let ended = app
        .events
        .lock()
        .unwrap()
        .iter()
        .filter(|event| matches!(event, Event::Spike { spike } if spike.seconds.is_some()))
        .count();
    assert_eq!(ended, 1);
    let spikes = app.ok(&id, "metrics", json!({ "do": "spikes" })).await;
    assert!(spikes[0]["seconds"].is_i64());
    app.ok(&id, "metrics", json!({ "do": "clear_spikes" }))
        .await;
}
