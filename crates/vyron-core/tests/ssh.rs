//! The SSH layer against real servers in the test rig.
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests")]

use std::future::Future;
use std::pin::Pin;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use vyron_core::error::{Error, ErrorCode};
use vyron_core::secret::Secret;
use vyron_core::ssh::{
    Chunk, ConnectFailure, Connection, Elevation, Exit, Input, Prompt, Questions, Report, Script,
    Shell, Stage, Target, TerminalRun, connect,
};
use vyron_core::store::{Auth, TrustedKey};
use vyron_testkit::{Account, KeyKind, SshServer, accounts, require_rig};

/// One server of each kind for all tests that leave it unchanged. They are removed when the
/// test program ends, because the rig ties them to it.
static DEBIAN: LazyLock<SshServer> = LazyLock::new(|| vyron_testkit::debian().unwrap());
static ALPINE: LazyLock<SshServer> = LazyLock::new(|| vyron_testkit::alpine().unwrap());

const LIMIT: Duration = Duration::from_secs(20);

/// Answers every question with the same text and remembers what was asked.
#[derive(Default)]
struct Answers {
    answer: Option<&'static str>,
    asked: Mutex<Vec<String>>,
}

impl Answers {
    fn with(answer: &'static str) -> Self {
        Self {
            answer: Some(answer),
            asked: Mutex::default(),
        }
    }
}

impl Questions for Answers {
    fn ask<'a>(
        &'a self,
        _title: &'a str,
        prompts: &'a [Prompt],
    ) -> Pin<Box<dyn Future<Output = Option<Vec<Secret>>> + Send + 'a>> {
        Box::pin(async move {
            self.asked
                .lock()
                .unwrap()
                .extend(prompts.iter().map(|p| p.text.clone()));
            self.answer
                .map(|answer| prompts.iter().map(|_| Secret::new(answer)).collect())
        })
    }
}

fn target(server: &SshServer, user: &str, auth: Auth) -> Target {
    Target {
        host: server.host().to_owned(),
        port: server.port(),
        username: user.to_owned(),
        auth,
        keepalive: Duration::from_secs(15),
        legacy_algorithms: false,
        jump: None,
    }
}

fn password(text: &str) -> Auth {
    Auth::Password {
        password: Some(Secret::new(text)),
    }
}

/// Accepts the host key like a user would: connect, look, trust, connect again.
async fn trust(target: &Target) -> TrustedKey {
    match connect(target, &[], &Answers::default(), &mut Report::default()).await {
        Err(ConnectFailure::HostKey(key)) => TrustedKey {
            host: key.host,
            port: key.port,
            key: key.key,
        },
        other => panic!("expected a question about the host key, got {other:?}"),
    }
}

async fn log_in(server: &SshServer, account: Account) -> Connection {
    let target = target(server, account.name, password(account.password));
    let trusted = [trust(&target).await];
    connect(
        &target,
        &trusted,
        &Answers::default(),
        &mut Report::default(),
    )
    .await
    .unwrap()
}

fn error(failure: ConnectFailure) -> Error {
    match failure {
        ConnectFailure::Other(error) => error,
        ConnectFailure::HostKey(key) => panic!("unexpected host key question: {key:?}"),
    }
}

async fn output(connection: &Connection, script: &Script) -> String {
    let output = connection
        .output(script, &Elevation::None, LIMIT, &CancellationToken::new())
        .await
        .unwrap();
    assert!(
        output.exit.is_success(),
        "{:?}: {}",
        output.exit,
        String::from_utf8_lossy(&output.err)
    );
    String::from_utf8(output.out).unwrap()
}

#[tokio::test]
async fn an_unknown_host_key_is_shown_before_anything_is_sent() {
    require_rig!();
    let target = target(&DEBIAN, accounts::PLAIN.name, password("never sent"));
    let mut report = Report::default();
    let failure = connect(&target, &[], &Answers::default(), &mut report)
        .await
        .unwrap_err();
    let ConnectFailure::HostKey(key) = failure else {
        panic!("{failure:?}")
    };
    assert!(
        DEBIAN
            .host_key_fingerprints()
            .unwrap()
            .contains(&key.fingerprint)
    );
    assert_eq!(key.trusted_fingerprint, None);
    assert_eq!(report.stage, Stage::HostKey);
    assert!(report.tried.is_empty());
}

#[tokio::test]
async fn a_changed_host_key_is_refused() {
    require_rig!();
    let server = vyron_testkit::debian().unwrap();
    let account = accounts::VYRON;
    let target = target(&server, account.name, password(account.password));
    let trusted = [trust(&target).await];
    connect(
        &target,
        &trusted,
        &Answers::default(),
        &mut Report::default(),
    )
    .await
    .unwrap();
    server.rotate_host_keys().unwrap();
    let mut report = Report::default();
    let failure = connect(&target, &trusted, &Answers::default(), &mut report)
        .await
        .unwrap_err();
    let ConnectFailure::HostKey(key) = failure else {
        panic!("{failure:?}")
    };
    assert!(
        key.trusted_fingerprint
            .is_some_and(|old| old != key.fingerprint)
    );
    assert!(report.tried.is_empty(), "no login may be tried");
}

#[tokio::test]
async fn every_trusted_key_type_is_recognised_again() {
    require_rig!();
    // The server has several host keys; whichever is trusted must be the one it is asked for.
    let lines = DEBIAN
        .exec_root("cat /etc/ssh/ssh_host_*_key.pub")
        .unwrap()
        .stdout;
    assert!(lines.lines().count() >= 2);
    for line in lines.lines() {
        let key = line
            .split_whitespace()
            .take(2)
            .collect::<Vec<_>>()
            .join(" ");
        let target = target(
            &DEBIAN,
            accounts::VYRON.name,
            password(accounts::VYRON.password),
        );
        let trusted = [TrustedKey {
            host: target.host.clone(),
            port: target.port,
            key,
        }];
        connect(
            &target,
            &trusted,
            &Answers::default(),
            &mut Report::default(),
        )
        .await
        .unwrap();
    }
}

#[tokio::test]
async fn passwords_log_in_on_both_systems() {
    require_rig!();
    for server in [&*DEBIAN, &*ALPINE] {
        let connection = log_in(server, accounts::VYRON).await;
        assert_eq!(output(&connection, &Script::new("id -un")).await, "vyron\n");
    }
}

#[tokio::test]
async fn a_wrong_password_is_reported_without_repeating_it() {
    require_rig!();
    let target = target(&DEBIAN, accounts::PLAIN.name, password("wrong-hunter2"));
    let trusted = [trust(&target).await];
    let (answers, mut report) = (Answers::default(), Report::default());
    let failure = connect(&target, &trusted, &answers, &mut report)
        .await
        .unwrap_err();
    let error = error(failure);
    assert_eq!(error.code, ErrorCode::AuthFailed);
    assert_eq!(report.stage, Stage::Login);
    assert!(
        report
            .accepted_methods
            .iter()
            .any(|method| method == "password"),
        "{report:?}"
    );
    assert!(
        answers.asked.lock().unwrap().is_empty(),
        "a saved password must not lead to questions"
    );
    assert!(!format!("{error:?}{report:?}{target:?}").contains("hunter2"));
}

#[tokio::test]
async fn every_key_format_logs_in() {
    require_rig!();
    let user = accounts::VYRON.name;
    for (kind, passphrase) in [
        (KeyKind::Ed25519, None),
        (KeyKind::Ed25519, Some("key phrase")),
        (KeyKind::Rsa, None),
    ] {
        let made = DEBIAN.generate_key(user, kind, passphrase).unwrap();
        for text in [Some(made.private_openssh), made.private_ppk]
            .into_iter()
            .flatten()
        {
            let auth = Auth::Key {
                private_key: Secret::new(text),
                passphrase: passphrase.map(Secret::new),
            };
            let target = target(&DEBIAN, user, auth);
            let trusted = [trust(&target).await];
            connect(
                &target,
                &trusted,
                &Answers::default(),
                &mut Report::default(),
            )
            .await
            .unwrap();
        }
    }
}

#[tokio::test]
async fn key_mistakes_are_explained() {
    require_rig!();
    let made = DEBIAN
        .generate_key(accounts::VYRON.name, KeyKind::Ed25519, Some("right"))
        .unwrap();
    for (text, phrase, expected) in [
        // Asked for, and the user of this test cancels.
        (made.private_openssh.as_str(), None, "login was cancelled"),
        (
            made.private_openssh.as_str(),
            Some("wrong"),
            "could not be opened with this passphrase",
        ),
        (made.public_line.as_str(), None, "not a private key"),
    ] {
        let auth = Auth::Key {
            private_key: Secret::new(text),
            passphrase: phrase.map(Secret::new),
        };
        let target = target(&DEBIAN, accounts::VYRON.name, auth);
        let trusted = [trust(&target).await];
        let failure = connect(
            &target,
            &trusted,
            &Answers::default(),
            &mut Report::default(),
        )
        .await;
        let message = error(failure.unwrap_err()).message;
        assert!(message.contains(expected), "{message}");
    }
}

#[tokio::test]
async fn questions_of_the_server_reach_the_user() {
    require_rig!();
    let target = target(&DEBIAN, accounts::VYRON.name, Auth::Interactive);
    let trusted = [trust(&target).await];
    let answers = Answers::with(accounts::VYRON.password);
    connect(&target, &trusted, &answers, &mut Report::default())
        .await
        .unwrap();
    assert_eq!(answers.asked.lock().unwrap().len(), 1);
    let failure = connect(
        &target,
        &trusted,
        &Answers::default(),
        &mut Report::default(),
    )
    .await;
    assert_eq!(error(failure.unwrap_err()).code, ErrorCode::Cancelled);
}

#[tokio::test]
async fn a_password_works_where_only_questions_are_allowed() {
    require_rig!();
    let server = vyron_testkit::debian().unwrap();
    server
        .exec_root("sed -i '1i PasswordAuthentication no\\nKbdInteractiveAuthentication yes' /etc/ssh/sshd_config")
        .unwrap();
    server.stop_sshd().unwrap();
    server.start_sshd().unwrap();
    let account = accounts::VYRON;
    let good = target(&server, account.name, password(account.password));
    let trusted = [trust(&good).await];
    let (answers, mut report) = (Answers::default(), Report::default());
    connect(&good, &trusted, &answers, &mut report)
        .await
        .unwrap();
    assert_eq!(report.tried, ["password", "keyboard-interactive"]);
    let bad = target(&server, account.name, password("wrong"));
    let failure = connect(&bad, &trusted, &answers, &mut report)
        .await
        .unwrap_err();
    assert_eq!(error(failure).code, ErrorCode::AuthFailed);
    assert!(answers.asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn unreachable_servers_say_how_far_it_came() {
    let mut report = Report::default();
    let mut target = Target {
        host: "127.0.0.1".into(),
        port: 1,
        username: "x".into(),
        auth: password("x"),
        keepalive: LIMIT,
        legacy_algorithms: false,
        jump: None,
    };
    let failure = connect(&target, &[], &Answers::default(), &mut report)
        .await
        .unwrap_err();
    assert_eq!(
        (error(failure).code, report.stage),
        (ErrorCode::Unreachable, Stage::Tcp)
    );
    target.host = "does-not-exist.invalid".into();
    let failure = connect(&target, &[], &Answers::default(), &mut report)
        .await
        .unwrap_err();
    assert_eq!(
        (error(failure).code, report.stage),
        (ErrorCode::Unreachable, Stage::Lookup)
    );
}

#[tokio::test]
async fn a_server_that_blocks_this_computer_is_explained() {
    require_rig!();
    let server = vyron_testkit::debian().unwrap();
    server
        .exec_root("sed -i 's/^PerSourcePenalties.*/PerSourcePenalties yes/' /etc/ssh/sshd_config.d/vyron-test.conf")
        .unwrap();
    server.stop_sshd().unwrap();
    server.start_sshd().unwrap();
    let target = target(&server, accounts::PLAIN.name, password("x"));
    for _ in 0..40 {
        let failure = connect(&target, &[], &Answers::default(), &mut Report::default()).await;
        if let Err(ConnectFailure::Other(error)) = failure {
            assert!(error.hint.unwrap().contains("block a computer"));
            return;
        }
    }
    panic!("the server never blocked us");
}

#[tokio::test]
async fn connects_through_a_jump_host() {
    require_rig!();
    let account = accounts::DEPLOY;
    let jump = target(&DEBIAN, account.name, password(account.password));
    let mut inner = target(&ALPINE, account.name, password(account.password));
    // Reachable under this name only from inside the rig network.
    inner.host = ALPINE.internal_host().to_owned();
    inner.port = 22;
    inner.jump = Some(Box::new(jump.clone()));
    let mut trusted = vec![trust(&jump).await];
    let failure = connect(
        &inner,
        &trusted,
        &Answers::default(),
        &mut Report::default(),
    )
    .await;
    let Err(ConnectFailure::HostKey(key)) = failure else {
        panic!("{failure:?}")
    };
    assert_eq!(
        key.host, inner.host,
        "the key of the inner server must be checked as well"
    );
    trusted.push(TrustedKey {
        host: key.host,
        port: key.port,
        key: key.key,
    });
    let connection = connect(
        &inner,
        &trusted,
        &Answers::default(),
        &mut Report::default(),
    )
    .await
    .unwrap();
    assert!(
        output(&connection, &Script::new("cat /etc/os-release"))
            .await
            .contains("Alpine")
    );
}

#[tokio::test]
async fn the_end_of_a_connection_is_noticed() {
    require_rig!();
    let server = vyron_testkit::alpine().unwrap();
    let connection = log_in(&server, accounts::VYRON).await;
    let cancel = CancellationToken::new();
    let script = Script::new("sleep 60");
    let running = connection.run(&script, &Elevation::None, None, &cancel, |_| {});
    let kill = async {
        tokio::time::sleep(Duration::from_millis(500)).await;
        server.stop_sshd().unwrap();
    };
    let (result, ()) = tokio::join!(running, kill);
    assert_eq!(result.unwrap_err().code, ErrorCode::Disconnected);
    tokio::time::timeout(LIMIT, connection.closed())
        .await
        .unwrap();
    assert!(connection.is_closed());
}

#[tokio::test]
async fn any_value_survives_the_shells_of_both_systems() {
    require_rig!();
    use proptest::prelude::*;
    use proptest::strategy::ValueTree as _;
    use proptest::test_runner::TestRunner;
    let mut runner = TestRunner::default();
    let one = prop::collection::vec(1_u8.., 0..80);
    let mut values = prop::collection::vec(one, 300)
        .new_tree(&mut runner)
        .unwrap()
        .current();
    for awkward in [
        "",
        "'",
        "''",
        "\\",
        "$HOME `id` $(id)",
        "-n",
        "a\nb\n",
        "\r\n",
        "*",
        "--vyron-script--",
        "}",
    ] {
        values.push(awkward.as_bytes().to_vec());
    }
    let mut script = Script::new("printf '%s\\0'");
    let mut expected = Vec::new();
    for value in &values {
        script = script.text(" ").arg(value).unwrap();
        expected.extend_from_slice(value);
        expected.push(0);
    }
    for server in [&*DEBIAN, &*ALPINE] {
        let connection = log_in(server, accounts::PLAIN).await;
        for (elevation, account) in [
            (Elevation::None, None),
            (Elevation::Sudo, Some(accounts::DEPLOY)),
        ] {
            let connection = match account {
                Some(account) => &log_in(server, account).await,
                None => &connection,
            };
            let got = connection
                .output(&script, &elevation, LIMIT, &CancellationToken::new())
                .await
                .unwrap();
            assert_eq!(got.out, expected);
        }
    }
}

#[tokio::test]
async fn output_channels_status_folder_and_environment() {
    require_rig!();
    for server in [&*DEBIAN, &*ALPINE] {
        let connection = log_in(server, accounts::VYRON).await;
        let script = Script::new("pwd; printf %s \"$GREETING\"; echo problem >&2; exit 7")
            .with_env("GREETING", "it's $HOME")
            .unwrap()
            .in_folder("/usr/share")
            .unwrap();
        let got = connection
            .output(&script, &Elevation::None, LIMIT, &CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(got.exit, Exit::Code(7));
        assert_eq!(
            String::from_utf8(got.out).unwrap(),
            "/usr/share\nit's $HOME"
        );
        assert_eq!(got.err, b"problem\n");
    }
}

#[tokio::test]
async fn sudo_with_and_without_a_password() {
    require_rig!();
    let whoami = Script::new("id -un; cat | wc -c");
    let none = CancellationToken::new();
    for server in [&*DEBIAN, &*ALPINE] {
        let deploy = log_in(server, accounts::DEPLOY).await;
        let got = deploy
            .output(&whoami, &Elevation::Sudo, LIMIT, &none)
            .await
            .unwrap();
        assert_eq!(
            String::from_utf8(got.out).unwrap().replace(' ', ""),
            "root\n0\n"
        );

        let vyron = log_in(server, accounts::VYRON).await;
        let right = Elevation::SudoPassword(Secret::new(accounts::VYRON.password));
        for _ in 0..2 {
            let got = vyron.output(&whoami, &right, LIMIT, &none).await.unwrap();
            assert_eq!(
                String::from_utf8(got.out).unwrap().replace(' ', ""),
                "root\n0\n"
            );
            assert_eq!(got.err, b"", "the password must not end up as a command");
        }
        // A saved password must also work where sudo does not ask for one.
        let got = deploy.output(&whoami, &right, LIMIT, &none).await.unwrap();
        assert_eq!(
            String::from_utf8(got.out).unwrap().replace(' ', ""),
            "root\n0\n"
        );
        assert_eq!(got.err, b"");
    }
}

#[tokio::test]
async fn a_wrong_sudo_password_is_tried_once_only() {
    require_rig!();
    let server = vyron_testkit::debian().unwrap();
    server
        .exec_root("echo 'Defaults logfile=/var/log/sudo-test.log' > /etc/sudoers.d/log && chmod 440 /etc/sudoers.d/log")
        .unwrap();
    let connection = log_in(&server, accounts::VYRON).await;
    let wrong = Elevation::SudoPassword(Secret::new("not the password"));
    let script = Script::new("echo must not run");
    let result = connection
        .output(&script, &wrong, LIMIT, &CancellationToken::new())
        .await;
    assert_eq!(result.unwrap_err().code, ErrorCode::SudoRefused);
    // sudo itself counts the attempts. It would have allowed three.
    let log = server
        .exec_root("cat /var/log/sudo-test.log")
        .unwrap()
        .stdout
        .replace("\n    ", " ");
    assert!(log.contains("1 incorrect password attempt"), "{log}");
    let plain = log_in(&server, accounts::PLAIN).await;
    let right = Elevation::SudoPassword(Secret::new(accounts::PLAIN.password));
    let result = plain
        .output(&script, &right, LIMIT, &CancellationToken::new())
        .await;
    assert_eq!(
        result.unwrap_err().code,
        ErrorCode::SudoRefused,
        "a user without sudo rights"
    );
}

#[tokio::test]
async fn secrets_are_not_in_the_process_list() {
    require_rig!();
    let connection = log_in(&DEBIAN, accounts::VYRON).await;
    let script = Script::new("token=")
        .arg("tok-hunter2")
        .unwrap()
        .text("\nsleep 0.2; cat /proc/[0-9]*/cmdline | tr '\\0' ' '");
    let elevation = Elevation::SudoPassword(Secret::new(accounts::VYRON.password));
    let got = connection
        .output(&script, &elevation, LIMIT, &CancellationToken::new())
        .await
        .unwrap();
    let list = String::from_utf8_lossy(&got.out);
    assert!(
        list.contains("sudo"),
        "the list must show the processes of this test: {list}"
    );
    assert!(!list.contains("tok-hunter2") && !list.contains(accounts::VYRON.password));
}

#[tokio::test]
async fn big_scripts_and_big_output_do_not_block_each_other() {
    require_rig!();
    let connection = log_in(&DEBIAN, accounts::VYRON).await;
    let value = vec![b'x'; 3 * 1024 * 1024];
    let script = Script::new("v=")
        .arg(&value)
        .unwrap()
        .text("; printf %s \"$v\"; printf %s \"$v\"");
    let got = connection
        .output(&script, &Elevation::None, LIMIT, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(got.out.len(), 2 * value.len());
}

#[tokio::test]
async fn slow_scripts_time_out_and_can_be_cancelled() {
    require_rig!();
    let connection = log_in(&DEBIAN, accounts::VYRON).await;
    let script = Script::new("sleep 30");
    let started = Instant::now();
    let result = connection
        .output(
            &script,
            &Elevation::None,
            Duration::from_millis(300),
            &CancellationToken::new(),
        )
        .await;
    assert_eq!(result.unwrap_err().code, ErrorCode::Timeout);
    let cancel = CancellationToken::new();
    let later = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(300)).await;
        later.cancel();
    });
    let result = connection
        .run(&script, &Elevation::None, None, &cancel, |_: Chunk<'_>| {})
        .await;
    assert_eq!(result.unwrap_err().code, ErrorCode::Cancelled);
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_eq!(
        output(&connection, &Script::new("echo still usable")).await,
        "still usable\n"
    );
}

async fn in_terminal(
    connection: &Connection,
    script: &Script,
    shell: &str,
    cancel: &CancellationToken,
    input: mpsc::UnboundedReceiver<Input>,
    mut on_output: impl FnMut(&[u8]),
) -> vyron_core::Result<Exit> {
    let (output, mut from_server) = mpsc::channel(16);
    let run = connection.run_in_terminal(TerminalRun {
        script,
        shell: Shell::Login(shell),
        size: (80, 24),
        limit: Some(LIMIT),
        cancel,
        input,
        output,
    });
    let show = async {
        while let Some(bytes) = from_server.recv().await {
            on_output(&bytes);
        }
    };
    tokio::join!(run, show).0
}

#[tokio::test]
async fn project_commands_find_tools_of_version_managers() {
    require_rig!();
    let connection = log_in(&DEBIAN, accounts::VYRON).await;
    let script = Script::written_by_user("vmtool");
    let plain = connection
        .output(&script, &Elevation::None, LIMIT, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(
        plain.exit,
        Exit::Code(127),
        "the tool must be missing without the login shell"
    );
    for shell in ["", "bash"] {
        let (_keep, input) = mpsc::unbounded_channel();
        let exit = in_terminal(
            &connection,
            &script,
            shell,
            &CancellationToken::new(),
            input,
            |_| {},
        )
        .await
        .unwrap();
        assert_eq!(exit, Exit::Code(0));
    }
}

#[tokio::test]
async fn terminals_take_input_and_stop_on_cancel() {
    require_rig!();
    for server in [&*DEBIAN, &*ALPINE] {
        let connection = log_in(server, accounts::VYRON).await;
        let (send, input) = mpsc::unbounded_channel();
        send.send(Input::Resize {
            columns: 100,
            rows: 30,
        })
        .unwrap();
        send.send(Input::Bytes(b"it's me\n".to_vec())).unwrap();
        let mut seen = Vec::new();
        let script = Script::written_by_user("read -r name; echo \"hello $name\"; exit 3");
        let exit = in_terminal(
            &connection,
            &script,
            "",
            &CancellationToken::new(),
            input,
            |bytes| {
                seen.extend_from_slice(bytes);
            },
        )
        .await
        .unwrap();
        assert_eq!(exit, Exit::Code(3));
        assert!(String::from_utf8_lossy(&seen).contains("hello it's me"));

        let cancel = CancellationToken::new();
        let later = cancel.clone();
        let (_keep, input) = mpsc::unbounded_channel();
        let script = Script::written_by_user("echo started; sleep 4321");
        let result = in_terminal(&connection, &script, "", &cancel, input, |bytes| {
            if String::from_utf8_lossy(bytes).contains("started") {
                later.cancel();
            }
        })
        .await;
        assert_eq!(result.unwrap_err().code, ErrorCode::Cancelled);
        gone(server, "[s]leep 4321").await;
    }
}

/// Cancelling has to work on programs that ignore Ctrl-C too.
async fn stops_what_ignores_the_interrupt(server: &SshServer) {
    let connection = log_in(server, accounts::VYRON).await;
    let cancel = CancellationToken::new();
    let later = cancel.clone();
    let (_keep, input) = mpsc::unbounded_channel();
    let script = Script::written_by_user("trap '' INT; echo started; sleep 5432");
    let started = Instant::now();
    let result = in_terminal(&connection, &script, "", &cancel, input, |bytes| {
        if String::from_utf8_lossy(bytes).contains("started") {
            later.cancel();
        }
    })
    .await;
    assert_eq!(result.unwrap_err().code, ErrorCode::Cancelled);
    assert!(
        started.elapsed() >= Duration::from_secs(5),
        "it must get time to stop"
    );
    gone(server, "[s]leep 5432").await;
}

#[tokio::test]
async fn a_program_that_ignores_the_interrupt_is_stopped_on_debian() {
    require_rig!();
    stops_what_ignores_the_interrupt(&DEBIAN).await;
}

#[tokio::test]
async fn a_program_that_ignores_the_interrupt_is_stopped_on_alpine() {
    require_rig!();
    stops_what_ignores_the_interrupt(&ALPINE).await;
}

/// Waits a moment for a program to disappear: the server ends it after the terminal closed.
async fn gone(server: &SshServer, pattern: &str) {
    let mut left = String::new();
    for _ in 0..20 {
        left = server
            .exec_root(&format!("ps -ef | grep '{pattern}' || true"))
            .unwrap()
            .stdout;
        if left.is_empty() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("still running on the server: {left}");
}
