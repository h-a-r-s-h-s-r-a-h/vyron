#![allow(clippy::unwrap_used, clippy::float_cmp, reason = "tests")]

use super::read::{bytes, containers, networks, stats, table, usage};
use super::*;

#[test]
fn sizes_of_both_engines() {
    for (text, size) in [
        ("0B", 0.0),
        ("12.7MB", 12.7e6),
        ("8.75 MB", 8.75e6),
        ("1.5KiB", 1536.0),
        ("1.2kB", 1200.0),
        (" 2GiB", 2_147_483_648.0),
        ("N/A", 0.0),
    ] {
        assert!((bytes(text) - size).abs() < 1.0, "{text}");
    }
}

#[test]
fn containers_and_the_state_of_their_stacks() {
    let line = |name: &str, stack: &str, state: &str, policy: &str| {
        format!(
            r#"{{"Id":"a","Name":"/{name}","State":{state},"Image":"sha256:1","Ports":{{"80/tcp":[{{"HostIp":"0.0.0.0","HostPort":"80"}},{{"HostIp":"::","HostPort":"80"}}],"81/tcp":null}},"Labels":{{"com.docker.compose.project":"{stack}","com.docker.compose.project.config_files":"/a/b.yml,/a/c.yml"}},"RestartPolicy":{{"Name":"{policy}"}}}}"#
        )
    };
    let text = [
        line(
            "a",
            "one",
            r#"{"Status":"running","Health":{"Status":"healthy"}}"#,
            "always",
        ),
        line("b", "one", r#"{"Status":"exited","ExitCode":0}"#, "no"),
        line(
            "c",
            "two",
            r#"{"Status":"running","Health":{"Status":"unhealthy"}}"#,
            "no",
        ),
        line("d", "three", r#"{"Status":"running"}"#, "no"),
        line(
            "e",
            "three",
            r#"{"Status":"exited","ExitCode":0}"#,
            "always",
        ),
        line(
            "f",
            "four",
            r#"{"Status":"exited","ExitCode":1,"OOMKilled":true}"#,
            "no",
        ),
        "not json".to_owned(),
    ]
    .join("\n");
    let (found, stacks) = containers(&text);
    assert_eq!(found.len(), 6);
    // Listed once, not again for IPv6.
    assert_eq!(found[0].ports.len(), 1);
    assert_eq!(found[2].health.as_deref(), Some("unhealthy"));
    assert!(found[5].out_of_memory);
    let states: Vec<_> = stacks
        .iter()
        .map(|stack| (stack.name.as_str(), stack.state))
        .collect();
    assert_eq!(
        states,
        [
            ("four", "stopped"),
            ("one", "running"),
            ("three", "partly"),
            ("two", "partly")
        ]
    );
    assert_eq!(stacks[0].files, ["/a/b.yml", "/a/c.yml"]);
}

#[test]
fn tables_and_lists() {
    let found = stats("ab\t3.37%\t1.5MiB / 64MiB\t1.2kB / 126B\t0B / 2MB\t2\nbroken\n");
    assert_eq!(found.len(), 1);
    assert_eq!(
        (found[0].cpu, found[0].memory, found[0].written),
        (3.37, 1_572_864.0, 2e6)
    );
    let top = table("PID   USER   COMMAND\n408   root   sh -c echo hi\n");
    assert_eq!(top.rows, [["408", "root", "sh -c echo hi"]]);
    let used = usage(
        r#"{"Active":"1","Reclaimable":"1.5GB (40%)","Size":"3GB","TotalCount":"7","Type":"Images"}"#,
    );
    assert_eq!((used[0].total, used[0].reclaimable), (7, 1.5e9));
    let nets = networks(
        &serde_json::json!([{ "name": "podman", "subnets": [{ "subnet": "10.88.0.0/16" }] }]),
    );
    assert_eq!(nets[0].subnets, ["10.88.0.0/16"]);
}

#[test]
fn names_are_checked() {
    for name in ["web", "0a1b", "my_app.web-1"] {
        assert!(check_name(name).is_ok());
    }
    for name in ["", "-a", "a b", "a;b", "a/b", ".a", "ä"] {
        assert!(check_name(name).is_err(), "{name}");
    }
    assert!(check_image("host:5000/a/b:1.2@sha256:00").is_ok());
    for name in ["", "--all-tags", "a b", "$(x)", "a\nb"] {
        assert!(check_image(name).is_err(), "{name}");
    }
}
