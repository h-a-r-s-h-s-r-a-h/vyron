//! Terminals through the core, as the interface uses them.
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests")]

mod common;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::App;
use serde_json::{Value, json};
use vyron_core::core::{End, StreamMessage};
use vyron_core::error::ErrorCode;
use vyron_testkit::{accounts, alpine, debian, require_rig};

#[derive(Default)]
struct Seen {
    output: Vec<u8>,
    end: Option<End>,
}

struct Terminal<'a> {
    app: &'a App,
    id: u64,
    seen: Arc<Mutex<Seen>>,
}

impl<'a> Terminal<'a> {
    /// `shows` is whether output is confirmed, as a working interface does.
    fn open(app: &'a App, server: &str, extra: Value, shows: bool) -> Self {
        let mut request = json!({ "kind": "terminal", "columns": 80, "rows": 24 });
        for (name, value) in extra.as_object().unwrap() {
            request[name] = value.clone();
        }
        let seen = Arc::new(Mutex::new(Seen::default()));
        let id = Arc::new(Mutex::new(0));
        let (list, core, own_id) = (seen.clone(), app.core.clone(), id.clone());
        let opened = app
            .core
            .open_stream(server, request, move |message| match message {
                StreamMessage::Output(bytes) => {
                    if shows {
                        core.stream_shown(*own_id.lock().unwrap(), bytes.len());
                    }
                    list.lock().unwrap().output.extend(bytes);
                }
                StreamMessage::End(end) => list.lock().unwrap().end = Some(end),
            })
            .unwrap();
        *id.lock().unwrap() = opened;
        Self {
            app,
            id: opened,
            seen,
        }
    }

    fn type_in(&self, text: &str) {
        let bytes = text.as_bytes().to_vec();
        self.app.core.stream_input(self.id, bytes).unwrap();
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.seen.lock().unwrap().output).into_owned()
    }

    async fn wait(&self, what: &str, done: impl Fn(&Seen) -> bool) {
        let until = Instant::now() + Duration::from_secs(20);
        while !done(&self.seen.lock().unwrap()) {
            assert!(Instant::now() < until, "no {what} in: {}", self.text());
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    async fn wait_for(&self, text: &str) {
        self.wait(text, |seen| {
            String::from_utf8_lossy(&seen.output).contains(text)
        })
        .await;
    }

    async fn end(&self) -> End {
        self.wait("end", |seen| seen.end.is_some()).await;
        self.seen.lock().unwrap().end.clone().unwrap()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn opens_in_a_folder_resizes_and_ends() {
    require_rig!();
    for server in [debian().unwrap(), alpine().unwrap()] {
        let app = App::new();
        let id = app.open(&server, accounts::DEPLOY).await;
        let folder = "/tmp/it's a \"folder\" $(x)";
        app.ok(
            &id,
            "files",
            json!({ "do": "create_folder", "path": folder }),
        )
        .await;
        let terminal = Terminal::open(&app, &id, json!({ "folder": folder }), true);
        app.core.stream_resize(terminal.id, 101, 33);
        terminal.type_in("echo \"<$(pwd)>\" \"[$(stty size)]\" $TERM\r");
        terminal
            .wait_for(&format!("<{folder}> [33 101] xterm-256color"))
            .await;
        terminal.type_in("cd /\r");
        app.ok(
            &id,
            "terminals",
            json!({ "do": "cd", "id": terminal.id, "path": folder }),
        )
        .await;
        terminal.type_in("echo \"now $PWD\"; exit 7\r");
        terminal.wait_for(&format!("now {folder}")).await;
        assert_eq!(terminal.end().await.exit, Some(7));
        let gone = app
            .on(
                &id,
                "terminals",
                json!({ "do": "cd", "id": terminal.id, "path": "/" }),
            )
            .await;
        assert_eq!(gone.unwrap_err().code, ErrorCode::NotFound);

        // A folder that is gone still gives a shell.
        let terminal = Terminal::open(&app, &id, json!({ "folder": "/gone" }), true);
        terminal.wait_for("could not open this folder").await;
        terminal.type_in("sleep 6543\r");
        tokio::time::sleep(Duration::from_millis(300)).await;
        app.core.stream_close(terminal.id);
        terminal.end().await;
        let mut left = String::from("not asked");
        for _ in 0..50 {
            left = server
                .exec_root("ps -ef | grep '[s]leep 6543' || true")
                .unwrap()
                .stdout;
            if left.is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert_eq!(left, "", "closing the terminal must end what runs in it");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn full_screen_programs_start_and_follow_the_size() {
    require_rig!();
    let server = debian().unwrap();
    let app = App::new();
    let id = app.open(&server, accounts::DEPLOY).await;
    // Program, how to leave it.
    for (program, quit) in [
        ("vi /etc/passwd", ":q!\r"),
        ("htop", "q"),
        ("nano /etc/hostname", "\x18"),
        ("less /etc/passwd", "q"),
    ] {
        let terminal = Terminal::open(&app, &id, json!({}), true);
        terminal.type_in(&format!("{program}; echo \"left $?\"\r"));
        terminal.wait_for("\x1b[?1049h").await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        let before = terminal.text().len();
        app.core.stream_resize(terminal.id, 120, 45);
        terminal
            .wait("drawing after the resize", |seen| {
                seen.output.len() > before + 100
            })
            .await;
        terminal.type_in(quit);
        terminal.wait_for("left 0").await;
        app.core.stream_close(terminal.id);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_flood_waits_for_the_interface_and_can_be_stopped() {
    require_rig!();
    let server = debian().unwrap();
    let app = App::new();
    let id = app.open(&server, accounts::DEPLOY).await;
    let terminal = Terminal::open(&app, &id, json!({}), false);
    terminal.type_in("yes 'a line of text that repeats'\r");
    let size = || terminal.seen.lock().unwrap().output.len();
    let mut last = 0;
    loop {
        tokio::time::sleep(Duration::from_millis(700)).await;
        if size() == last && last > 1_000_000 {
            break;
        }
        last = size();
    }
    assert!(last <= 4 * 1024 * 1024, "{last}");
    terminal.type_in("\x03");
    terminal.type_in("echo stopped-$((40 + 2))\r");
    let until = Instant::now() + Duration::from_secs(20);
    let mut shown = 0;
    while !terminal.text().ends_with("stopped-42\r\n") && !terminal.text().contains("stopped-42\r")
    {
        let now = size();
        app.core.stream_shown(terminal.id, now - shown);
        shown = now;
        assert!(Instant::now() < until, "Ctrl-C did not stop it");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_megabyte_can_be_pasted() {
    require_rig!();
    let server = debian().unwrap();
    let app = App::new();
    let id = app.open(&server, accounts::DEPLOY).await;
    let terminal = Terminal::open(&app, &id, json!({}), true);
    let line = "0123456789abcdef".repeat(4);
    let text = format!("{line}\n").repeat(16_132);
    terminal.type_in("cat > /tmp/pasted\r");
    tokio::time::sleep(Duration::from_millis(300)).await;
    terminal.type_in(&text);
    terminal.type_in("\x04");
    terminal.type_in("wc -c < /tmp/pasted; grep -vcx ");
    terminal.type_in(&format!("{line} /tmp/pasted\r"));
    terminal.wait_for(&format!("{}\r\n0\r\n", text.len())).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_start_command_brings_the_same_session_back() {
    require_rig!();
    let command = "command -v tmux >/dev/null && exec tmux new -A -s vyron";
    let (server, without) = (debian().unwrap(), alpine().unwrap());
    let app = App::new();
    let extra = json!({ "terminal_command": command });
    let id = app.save(&server, accounts::DEPLOY, extra.clone()).await;
    app.connect(&id).await;
    let terminal = Terminal::open(&app, &id, json!({}), true);
    terminal.wait_for("[vyron]").await;
    terminal.type_in("MARK=still-$((40 + 2))\r");
    tokio::time::sleep(Duration::from_millis(300)).await;
    app.core.stream_close(terminal.id);
    terminal.end().await;

    let sessions = app.ok(&id, "terminals", json!({ "do": "sessions" })).await;
    assert_eq!(sessions[0]["name"], "vyron");
    for extra in [
        json!({}),
        json!({ "attach": { "tool": "tmux", "name": "vyron" } }),
    ] {
        let terminal = Terminal::open(&app, &id, extra, true);
        terminal.wait_for("[vyron]").await;
        terminal.type_in("echo $MARK\r");
        terminal.wait_for("still-42").await;
        app.core.stream_close(terminal.id);
        terminal.end().await;
    }

    server
        .exec_root("su deploy -c 'screen -dmS job sleep 600'")
        .unwrap();
    let sessions = app.ok(&id, "terminals", json!({ "do": "sessions" })).await;
    let screen = &sessions.as_array().unwrap()[1];
    assert_eq!(
        (&screen["tool"], &screen["note"]),
        (&json!("screen"), &json!("detached"))
    );
    assert!(screen["name"].as_str().unwrap().ends_with(".job"));

    let id = app.save(&without, accounts::DEPLOY, extra).await;
    app.connect(&id).await;
    let terminal = Terminal::open(&app, &id, json!({}), true);
    terminal.type_in("echo plain-$((40 + 2))\r");
    terminal.wait_for("plain-42").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn locked_and_read_only_are_respected_and_the_folder_is_reported() {
    require_rig!();
    let server = debian().unwrap();
    let app = App::new();
    let id = app.open(&server, accounts::DEPLOY).await;
    let terminal = Terminal::open(&app, &id, json!({ "folder": "/etc/ssh" }), true);
    terminal.wait_for("\x1b]633;P;Cwd=/etc/ssh\x07").await;

    app.core
        .vault()
        .set_password("a long enough password")
        .unwrap();
    app.core.lock();
    let typed = app
        .core
        .stream_input(terminal.id, b"touch /tmp/typed\r".to_vec());
    assert_eq!(typed.unwrap_err().code, ErrorCode::VaultLocked);
    let request = json!({ "kind": "terminal", "columns": 80, "rows": 24 });
    let opened = app.core.open_stream(&id, request.clone(), |_| {});
    assert_eq!(opened.unwrap_err().code, ErrorCode::VaultLocked);
    app.core
        .vault()
        .unlock(Some("a long enough password"))
        .unwrap();
    terminal.type_in("echo back-$((40 + 2))\r");
    terminal.wait_for("back-42").await;

    let locked = app
        .save(&server, accounts::DEPLOY, json!({ "read_only": true }))
        .await;
    app.connect(&locked).await;
    let opened = app.core.open_stream(&locked, request, |_| {});
    assert_eq!(opened.unwrap_err().code, ErrorCode::ServerReadOnly);

    // A lost connection is told apart from a shell that ended.
    server
        .exec_root("pkill -KILL -u deploy sshd; pkill -KILL sshd-session")
        .ok();
    assert_eq!(
        terminal.end().await.error.unwrap().code,
        ErrorCode::Disconnected
    );
}
