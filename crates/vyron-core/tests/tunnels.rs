//! Tunnels against real SSH servers.
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests")]

mod common;

use std::time::{Duration, Instant};

use common::{App, code};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use vyron_core::core::{Event, State};
use vyron_testkit::{SshServer, accounts, alpine, debian, require_rig};

/// Something on the server that answers every connection with `text` and what it was sent.
fn echo(server: &SshServer, port: u16, text: &str) {
    server
        .exec_root(&format!(
            "cat > /tmp/echo-{port}.sh <<'EOF'\nprintf '%s ' {text}; head -c 4\nEOF
             chmod +x /tmp/echo-{port}.sh"
        ))
        .unwrap()
        .into_stdout()
        .unwrap();
    let started = server
        .exec_root(&format!(
            "nohup nc -lk -s 127.0.0.1 -p {port} -e sh /tmp/echo-{port}.sh >/dev/null 2>&1 &
             for i in $(seq 50); do grep -qi ':{port:04X} ' /proc/net/tcp && exit 0; sleep 0.1; done; exit 1"
        ))
        .unwrap();
    assert!(started.success(), "{started:?}");
}

async fn exchange(mut stream: TcpStream) -> String {
    stream.write_all(b"ping").await.unwrap();
    let mut text = String::new();
    // A refused connection may also end with an error.
    let _ = tokio::time::timeout(Duration::from_secs(10), stream.read_to_string(&mut text))
        .await
        .expect("an answer");
    text
}

async fn ask(port: u64) -> String {
    let port = u16::try_from(port).unwrap();
    exchange(TcpStream::connect(("127.0.0.1", port)).await.unwrap()).await
}

async fn list(app: &App, id: &str) -> Vec<Value> {
    app.ok(id, "tunnels", json!({ "do": "list" }))
        .await
        .as_array()
        .unwrap()
        .clone()
}

async fn until(app: &App, id: &str, what: impl Fn(&Value) -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        let list = list(app, id).await;
        if list.iter().any(&what) {
            return;
        }
        assert!(Instant::now() < end, "{list:?}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

fn tunnel(name: &str, route: &Value) -> Value {
    json!({ "do": "save", "tunnel": { "id": "", "server": "", "name": name, "route": route } })
}

#[tokio::test(flavor = "multi_thread")]
async fn to_the_server_and_back() {
    require_rig!();
    let server = alpine().unwrap();
    echo(&server, 9100, "hello");
    let app = App::new();
    let id = app.open(&server, accounts::VYRON).await;
    let tunnels = async |request: Value| app.on(&id, "tunnels", request).await;

    // One that is only opened: any free port, and the same again for the same place.
    let web =
        json!({ "do": "open", "name": "Shop", "host": "localhost", "port": 9100, "web": true });
    let port = tunnels(web.clone()).await.unwrap().as_u64().unwrap();
    assert_eq!(tunnels(web).await.unwrap(), port);
    assert_eq!(ask(port).await, "hello ping");
    let shown = list(&app, &id).await;
    assert_eq!(
        (&shown[0]["saved"], &shown[0]["web"]),
        (&json!(false), &json!(true))
    );
    assert_eq!(shown[0]["running"]["total"], 1);

    // Only programs of this computer reach it.
    let own = std::net::UdpSocket::bind("0.0.0.0:0").unwrap();
    own.connect("192.0.2.1:9").unwrap();
    let address = own.local_addr().unwrap().ip();
    if !address.is_loopback() {
        let port = u16::try_from(port).unwrap();
        assert!(TcpStream::connect((address, port)).await.is_err());
    }

    // The number of open connections, and nothing at the other end.
    let held = TcpStream::connect(("127.0.0.1", u16::try_from(port).unwrap()))
        .await
        .unwrap();
    until(&app, &id, |t| t["running"]["connections"] == 1).await;
    drop(held);
    until(&app, &id, |t| t["running"]["connections"] == 0).await;
    let nothing = json!({ "do": "open", "name": "x", "host": "127.0.0.1", "port": 9199 });
    let empty = tunnels(nothing).await.unwrap().as_u64().unwrap();
    assert_eq!(ask(empty).await, "");
    until(&app, &id, |t| {
        t["running"]["error"]["code"] == "unreachable"
    })
    .await;

    // A saved one with a port that is taken, then with a free one.
    let route = json!({ "kind": "local", "local_port": port, "host": "127.0.0.1", "port": 9100 });
    let saved = tunnels(tunnel("Saved", &route)).await.unwrap();
    let error = tunnels(json!({ "do": "start", "id": saved }))
        .await
        .unwrap_err();
    assert!(error.message.contains("already used"), "{error:?}");
    let mut changed = tunnel(
        "Saved",
        &json!({ "kind": "local", "local_port": 0, "host": "127.0.0.1", "port": 9100 }),
    );
    changed["tunnel"]["id"] = saved.clone();
    tunnels(changed).await.unwrap();
    tunnels(json!({ "do": "start", "id": saved }))
        .await
        .unwrap();
    let running = list(&app, &id).await[0]["running"]["port"]
        .as_u64()
        .unwrap();
    assert_eq!(ask(running).await, "hello ping");
    tunnels(json!({ "do": "stop", "id": saved })).await.unwrap();
    assert!(
        TcpStream::connect(("127.0.0.1", u16::try_from(running).unwrap()))
            .await
            .is_err()
    );

    // From the server to this computer.
    let here = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let route = json!({ "kind": "remote", "remote_port": 9300, "host": "127.0.0.1",
                        "port": here.local_addr().unwrap().port() });
    let back = tunnels(tunnel("Back", &route)).await.unwrap();
    tunnels(json!({ "do": "start", "id": back })).await.unwrap();
    let answer = tokio::spawn(async move {
        let (mut stream, _) = here.accept().await.unwrap();
        stream.write_all(b"from here").await.unwrap();
    });
    let heard = server
        .exec_root("nc 127.0.0.1 9300 </dev/null; grep -i ':2454 ' /proc/net/tcp")
        .unwrap()
        .stdout;
    answer.await.unwrap();
    assert!(heard.starts_with("from here"), "{heard}");
    assert!(
        heard.contains("0100007F:2454"),
        "only on the loopback: {heard}"
    );
    tunnels(json!({ "do": "stop", "id": back })).await.unwrap();
    let gone = server
        .exec_root("sleep 0.3; netstat -ltn | grep -c :9300")
        .unwrap()
        .stdout;
    assert_eq!(gone.trim(), "0");

    // Through the proxy, by name and by address.
    let socks = tunnels(tunnel(
        "Proxy",
        &json!({ "kind": "socks", "local_port": 0 }),
    ))
    .await
    .unwrap();
    tunnels(json!({ "do": "start", "id": socks }))
        .await
        .unwrap();
    let all = list(&app, &id).await;
    let proxy = all.iter().find(|t| t["name"] == "Proxy").unwrap()["running"]["port"]
        .as_u64()
        .unwrap();
    let through = async |request: &[u8]| {
        let mut stream = TcpStream::connect(("127.0.0.1", u16::try_from(proxy).unwrap()))
            .await
            .unwrap();
        stream.write_all(b"\x05\x01\x00").await.unwrap();
        stream.write_all(request).await.unwrap();
        let mut answer = [0; 12];
        stream.read_exact(&mut answer).await.unwrap();
        (answer[3], stream)
    };
    let (status, stream) = through(b"\x05\x01\x00\x03\x09localhost\x23\x8c").await;
    assert_eq!((status, exchange(stream).await), (0, "hello ping".into()));
    assert_ne!(
        through(b"\x05\x01\x00\x01\x7f\x00\x00\x01\x00\x01").await.0,
        0
    );

    for bad in [
        json!({ "kind": "local", "local_port": 0, "host": "-x", "port": 1 }),
        json!({ "kind": "local", "local_port": 0, "host": "a", "port": 0 }),
        json!({ "kind": "remote", "remote_port": 0, "host": "a", "port": 1 }),
    ] {
        assert_eq!(code(tunnels(tunnel("Bad", &bad)).await), "invalid_input");
    }

    // Disconnecting ends them all.
    app.ok(&id, "server", json!({ "do": "disconnect" })).await;
    assert!(list(&app, &id).await.iter().all(|t| t["running"].is_null()));
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(
        TcpStream::connect(("127.0.0.1", u16::try_from(port).unwrap()))
            .await
            .is_err()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn they_come_back_with_the_connection() {
    require_rig!();
    let server = alpine().unwrap();
    echo(&server, 9100, "again");
    let app = App::new();
    let id = app.save(&server, accounts::VYRON, json!({})).await;
    let here = TcpListener::bind("127.0.0.1:0").await.unwrap();
    for (name, route) in [
        (
            "In",
            json!({ "kind": "local", "local_port": 0, "host": "127.0.0.1", "port": 9100 }),
        ),
        (
            "Out",
            json!({ "kind": "remote", "remote_port": 9300, "host": "127.0.0.1",
                        "port": here.local_addr().unwrap().port() }),
        ),
        // This port is taken; the user is told.
        (
            "Taken",
            json!({ "kind": "local", "local_port": here.local_addr().unwrap().port(), "host": "127.0.0.1", "port": 1 }),
        ),
    ] {
        let mut request = tunnel(name, &route);
        request["tunnel"]["auto_start"] = json!(true);
        app.ok(&id, "tunnels", request).await;
    }
    app.connect(&id).await;
    until(&app, &id, |t| t["name"] == "Out" && !t["running"].is_null()).await;
    let port = list(&app, &id).await[0]["running"]["port"]
        .as_u64()
        .unwrap();
    assert_eq!(ask(port).await, "again ping");
    let end = Instant::now() + Duration::from_secs(10);
    while !app
        .events
        .lock()
        .unwrap()
        .iter()
        .any(|event| matches!(event, Event::TunnelFailed { name, .. } if name == "Taken"))
    {
        assert!(Instant::now() < end, "nobody was told");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    server.stop_sshd().unwrap();
    app.wait_for(&id, State::Reconnecting).await;
    until(&app, &id, |t| {
        t["name"] == "In" && t["running"]["waiting"] == true
    })
    .await;
    server.start_sshd().unwrap();
    app.wait_for(&id, State::Connected).await;
    // The same port as before.
    assert_eq!(ask(port).await, "again ping");
    let accept = tokio::spawn(async move { here.accept().await.unwrap() });
    let end = Instant::now() + Duration::from_secs(20);
    while !accept.is_finished() {
        assert!(Instant::now() < end, "the way back stayed closed");
        let _ = server.exec_root("nc 127.0.0.1 9300 </dev/null & sleep 0.2; kill $! 2>/dev/null");
    }

    // A login that is refused is not tried again, and the tunnels end.
    server
        .exec_root("echo 'vyron:another-pw' | chpasswd")
        .unwrap()
        .into_stdout()
        .unwrap();
    server.stop_sshd().unwrap();
    app.wait_for(&id, State::Reconnecting).await;
    server.start_sshd().unwrap();
    app.wait_for(&id, State::Failed).await;
    until(&app, &id, |t| t["name"] == "In" && t["running"].is_null()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn read_only_servers_and_servers_that_allow_none() {
    require_rig!();
    let server = debian().unwrap();
    server
        .exec_root("sed -i 's/^AllowTcpForwarding.*/AllowTcpForwarding no/' /etc/ssh/sshd_config.d/vyron-test.conf")
        .unwrap()
        .into_stdout()
        .unwrap();
    server.stop_sshd().unwrap();
    server.start_sshd().unwrap();
    let app = App::new();
    let id = app
        .save(&server, accounts::VYRON, json!({ "read_only": true }))
        .await;
    app.connect(&id).await;
    let port = app
        .ok(
            &id,
            "tunnels",
            json!({ "do": "open", "name": "x", "host": "127.0.0.1", "port": 22 }),
        )
        .await;
    assert_eq!(ask(port.as_u64().unwrap()).await, "");
    until(&app, &id, |t| {
        t["running"]["error"]["message"] == "This server allows no tunnels."
    })
    .await;
    let route = json!({ "kind": "remote", "remote_port": 9300, "host": "127.0.0.1", "port": 1 });
    let back = app.ok(&id, "tunnels", tunnel("Back", &route)).await;
    let started = app
        .on(&id, "tunnels", json!({ "do": "start", "id": back }))
        .await;
    assert_eq!(code(started), "server_read_only");
}
