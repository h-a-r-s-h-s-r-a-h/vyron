//! Git through the core: accounts, pulls, branches, and that no credential stays behind.
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests")]

mod common;

use std::sync::mpsc;
use std::time::Duration;

use common::{App, code};
use serde_json::{Value, json};
use vyron_core::core::{End, StreamMessage};
use vyron_testkit::{
    GitAccount, GitHttp, SshServer, accounts, alpine, debian, git_accounts, git_http, require_rig,
};

async fn add_account(app: &App, git: &GitHttp, account: GitAccount) -> String {
    let account = json!({ "id": "", "label": account.username, "host": git.hostname(),
        "username": account.username, "auth": { "kind": "token", "token": account.token } });
    app.app(json!({ "do": "save_git_account", "account": account, "check": false }))
        .await
        .unwrap()
        .as_str()
        .unwrap()
        .to_owned()
}

/// Runs a network action to its end and returns what it printed.
async fn network(app: &App, server: &str, mut request: Value) -> (String, End) {
    request["kind"] = json!("git");
    let (send, receive) = mpsc::channel();
    app.core
        .open_stream(server, request, move |message| {
            let _ = send.send(message);
        })
        .unwrap();
    tokio::task::spawn_blocking(move || {
        let mut text = Vec::new();
        loop {
            match receive.recv_timeout(Duration::from_secs(60)).unwrap() {
                StreamMessage::Output(bytes) => text.extend(bytes),
                StreamMessage::End(end) => {
                    return (String::from_utf8_lossy(&text).into_owned(), end);
                }
            }
        }
    })
    .await
    .unwrap()
}

fn failed(end: &End) -> &str {
    end.error
        .as_ref()
        .map_or("no error", |error| error.code.as_str())
}

/// Clones as the user of the server would have done long ago; the remote is then `url`.
fn prepare(server: &SshServer, git: &GitHttp, account: GitAccount, repo: &str, url: &str) {
    git.trust_on(server).unwrap();
    let script = format!(
        "set -e; cd ~; git -c credential.helper='!f() {{ echo username={}; echo password={}; }}; f' clone -q {} {repo}; \
         git -C {repo} remote set-url origin {url}; git config --global user.name T; git config --global user.email t@example.com",
        account.username,
        account.token,
        git.https_url(repo)
    );
    server
        .exec_as(accounts::VYRON.name, &script)
        .unwrap()
        .into_stdout()
        .unwrap();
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

#[tokio::test(flavor = "multi_thread")]
async fn pulls_with_a_token_and_leaves_no_trace() {
    require_rig!();
    for server in [debian().unwrap(), alpine().unwrap()] {
        let git = git_http().unwrap();
        prepare(
            &server,
            &git,
            git_accounts::ALICE,
            "alpha",
            &git.ssh_form_url("alpha"),
        );
        prepare(
            &server,
            &git,
            git_accounts::ALICE,
            "shared",
            &git.https_url("shared"),
        );
        // A credential store of the server that would like to save everything.
        on(&server, "git config --global credential.helper store");
        // Records the arguments of every process while the actions run.
        on(
            &server,
            "cat > watch.sh <<'W'\nwhile [ ! -e stop ]; do cat /proc/[0-9]*/cmdline 2>/dev/null; done | tr '\\0' ' ' > seen.txt; echo done > watched\nW\nnohup sh watch.sh >/dev/null 2>&1 &",
        );
        let app = App::new();
        let id = app.open(&server, accounts::VYRON).await;
        let alice = add_account(&app, &git, git_accounts::ALICE).await;
        for repo in ["alpha", "shared"] {
            let new = git
                .add_commit(repo, "main", "new.txt", "x", "add new")
                .unwrap();
            let path = format!("/home/vyron/{repo}");
            let (text, end) = network(
                &app,
                &id,
                json!({ "do": "pull", "path": path, "account": alice }),
            )
            .await;
            assert_eq!(end.exit, Some(0), "{text} {end:?}");
            assert_eq!(on(&server, &format!("git -C {repo} rev-parse HEAD")), new);
            assert!(!text.contains(git_accounts::ALICE.token));
        }
        // Pushing uses it as well.
        let (text, end) = network(
            &app,
            &id,
            json!({ "do": "push", "path": "/home/vyron/shared", "account": alice }),
        )
        .await;
        assert_eq!(end.exit, Some(0), "{text}");

        on(
            &server,
            "touch stop; for i in $(seq 100); do [ -e watched ] && break; sleep 0.1; done; grep -q 'git' seen.txt",
        );
        let trace = server
            .exec_root(&format!(
                "grep -rlF {} /home /root /tmp /etc /run /dev/shm /var 2>/dev/null; true",
                git_accounts::ALICE.token
            ))
            .unwrap()
            .stdout;
        assert_eq!(trace, "", "{:?}", server.flavor());
        assert_eq!(
            on(&server, "ls -a | grep -c '^.git-credentials$' || true"),
            "0"
        );
        assert_eq!(
            on(&server, "git -C alpha remote get-url origin"),
            git.ssh_form_url("alpha")
        );

        // The vault apart, VYRON itself keeps no trace either.
        let log = app
            .app(json!({ "do": "activity", "server": null, "text": "", "before": null }))
            .await
            .unwrap()
            .to_string();
        assert!(log.contains("git pull --ff-only") && !log.contains(git_accounts::ALICE.token));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn each_account_works_only_for_its_own_repositories() {
    require_rig!();
    let server = debian().unwrap();
    let git = git_http().unwrap();
    git.trust_on(&server).unwrap();
    let app = App::new();
    let id = app.open(&server, accounts::VYRON).await;
    let alice = add_account(&app, &git, git_accounts::ALICE).await;
    let bob = add_account(&app, &git, git_accounts::BOB).await;
    let clone = |repo: &str, account: Value, name: &str| json!({ "do": "clone", "path": "/home/vyron", "url": git.https_url(repo), "name": name, "account": account });
    for (repo, account, works) in [
        ("alpha", &alice, true),
        ("alpha", &bob, false),
        ("beta", &bob, true),
        ("beta", &alice, false),
    ] {
        let name = format!("{repo}-{}", &account[..8]);
        let (text, end) = network(&app, &id, clone(repo, json!(account), &name)).await;
        if works {
            assert_eq!(end.exit, Some(0), "{text}");
        } else {
            assert_eq!(failed(&end), "git_auth", "{text} {end:?}");
        }
    }
    // Without an account the server has only its own login, and has none here.
    let (_, end) = network(&app, &id, clone("alpha", json!(null), "own")).await;
    assert_eq!(failed(&end), "git_auth");
    let (_, end) = network(&app, &id, clone("public", json!(null), "open")).await;
    assert_eq!(end.exit, Some(0));

    let overview = app.app(json!({ "do": "overview" })).await.unwrap();
    assert_eq!(overview["git_accounts"][0]["auth"]["token"], json!(true));
    assert!(!overview.to_string().contains(git_accounts::BOB.token));
    let choices = overview["git_choices"].as_array().unwrap();
    assert!(
        choices
            .iter()
            .any(|choice| choice["path"] == "/home/vyron/open" && choice["account"].is_null())
    );

    // An account of another host is refused before anything runs.
    let other = json!({ "id": "", "label": "x", "host": "github.com", "username": "x",
        "auth": { "kind": "token", "token": "tok-other" } });
    let other = app
        .app(json!({ "do": "save_git_account", "account": other, "check": false }))
        .await
        .unwrap();
    let (_, end) = network(&app, &id, clone("alpha", other, "other")).await;
    assert!(end.error.unwrap().message.contains("github.com"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_is_used_from_memory_and_removed() {
    require_rig!();
    for server in [debian().unwrap(), alpine().unwrap()] {
        // The server is its own git host over SSH here.
        let key = server
            .generate_key(
                accounts::DEPLOY.name,
                vyron_testkit::KeyKind::Ed25519,
                Some("pass-phrase-1"),
            )
            .unwrap();
        server
            .exec_as(
                accounts::DEPLOY.name,
                "set -e; git init -q --bare repo.git; git init -q w; cd w; git -c user.name=a -c user.email=a@example.com commit -q --allow-empty -m first; git push -q ../repo.git HEAD:refs/heads/main; git -C ../repo.git symbolic-ref HEAD refs/heads/main",
            )
            .unwrap()
            .into_stdout()
            .unwrap();
        let app = App::new();
        let id = app.open(&server, accounts::VYRON).await;
        let account = json!({ "id": "", "label": "key", "host": "localhost", "username": "",
            "auth": { "kind": "key", "private_key": key.private_openssh, "passphrase": "pass-phrase-1" } });
        let account = app
            .app(json!({ "do": "save_git_account", "account": account, "check": false }))
            .await
            .unwrap();
        // Shows that the key was there while git ran, and only for its owner.
        let watch = "cat > hook.sh <<'W'\nwhile [ ! -e stop ]; do for d in /run/user/*/vyron.* /dev/shm/vyron.* /tmp/vyron.*; do [ -e \"$d/key\" ] && ls -ld \"$d\" \"$d/key\" >> keys.txt; done; done\nW\nnohup sh hook.sh >/dev/null 2>&1 &";
        on(&server, watch);
        let (text, end) = network(
            &app,
            &id,
            json!({ "do": "clone", "path": "/home/vyron", "url": "deploy@localhost:repo.git", "name": "copy", "account": account }),
        )
        .await;
        assert_eq!(end.exit, Some(0), "{text} {end:?}");
        assert_eq!(on(&server, "git -C copy log -1 --format=%s"), "first");
        on(&server, "touch stop");
        let modes = on(&server, "cut -c1-10 keys.txt | sort -u");
        assert_eq!(modes, "-rw-------\ndrwx------", "{:?}", server.flavor());
        let left = "ls -d /run/user/*/vyron.* /dev/shm/vyron.* /tmp/vyron.* 2>/dev/null; true";
        assert_eq!(server.exec_root(left).unwrap().stdout, "");
        let log = app
            .app(json!({ "do": "activity", "server": null, "text": "", "before": null }))
            .await
            .unwrap()
            .to_string();
        assert!(!log.contains("PRIVATE KEY"));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn branches_changes_and_history() {
    require_rig!();
    for server in [debian().unwrap(), alpine().unwrap()] {
        let git = git_http().unwrap();
        prepare(
            &server,
            &git,
            git_accounts::ALICE,
            "public",
            &git.https_url("public"),
        );
        let app = App::new();
        let id = app.open(&server, accounts::VYRON).await;
        let path = "/home/vyron/public";
        let ask = |mut request: Value| {
            request["path"] = json!(path);
            app.ok(&id, "git", request)
        };

        let status = ask(json!({ "do": "status" })).await;
        assert_eq!(status["branch"], "main");
        assert_eq!(status["described"], "v1.0.0");
        assert_eq!(status["head"]["subject"], "add version file");
        let none = app
            .ok(&id, "git", json!({ "do": "status", "path": "/tmp" }))
            .await;
        assert!(none.is_null());

        // A branch that exists only on the remote.
        let branches = ask(json!({ "do": "branches" })).await;
        assert!(
            branches
                .as_array()
                .unwrap()
                .iter()
                .any(|b| b["name"] == "origin/feature/login" && b["remote"] == true)
        );
        ask(json!({ "do": "switch", "branch": "origin/feature/login", "remote": true })).await;
        let status = ask(json!({ "do": "status" })).await;
        assert_eq!(
            (&status["branch"], &status["upstream"]),
            (&json!("feature/login"), &json!("origin/feature/login"))
        );
        ask(json!({ "do": "switch", "branch": "main", "remote": false })).await;
        ask(json!({ "do": "create_branch", "name": "try/this" })).await;
        for bad in ["-x", "a..b", "a b", "@{-1}", ""] {
            let request = json!({ "do": "create_branch", "name": bad, "path": path });
            assert_eq!(
                code(app.on(&id, "git", request).await),
                "invalid_input",
                "{bad}"
            );
        }
        ask(json!({ "do": "switch", "branch": "main", "remote": false })).await;
        ask(json!({ "do": "delete_branch", "name": "try/this", "force": false })).await;

        // Changed, new and oddly named files.
        on(
            &server,
            "cd public; echo v2 > version.txt; echo n > 'new file*.txt'; echo k > keep.txt",
        );
        let status = ask(json!({ "do": "status" })).await;
        assert_eq!(status["files"].as_array().unwrap().len(), 3);
        let diff = ask(json!({ "do": "diff", "file": "version.txt" })).await;
        assert!(diff.as_str().unwrap().contains("-v1\n+v2"));
        let diff = ask(json!({ "do": "diff", "file": "new file*.txt" })).await;
        assert!(diff.as_str().unwrap().contains("+n"), "{diff}");
        ask(json!({ "do": "stash", "message": "mine" })).await;
        let stashes = ask(json!({ "do": "stashes" })).await;
        assert!(stashes[0]["subject"].as_str().unwrap().contains("mine"));
        ask(json!({ "do": "pop_stash", "name": stashes[0]["name"] })).await;
        ask(json!({ "do": "discard", "files": ["version.txt", "new file*.txt"] })).await;
        assert_eq!(
            on(&server, "cat public/version.txt; ls public"),
            "v1\nREADME.md\nkeep.txt\nversion.txt"
        );
        assert_eq!(
            ask(json!({ "do": "clean_preview" })).await,
            json!(["keep.txt"])
        );
        ask(json!({ "do": "clean", "files": ["keep.txt"] })).await;

        // A pull that would overwrite, and its fix.
        git.add_commit("public", "main", "version.txt", "v3", "third")
            .unwrap();
        on(
            &server,
            "echo local >> public/README.md; echo v2 > public/version.txt",
        );
        let pull = json!({ "do": "pull", "path": path, "account": null });
        let (_, end) = network(&app, &id, pull.clone()).await;
        assert_eq!(failed(&end), "git_local_changes", "{end:?}");
        ask(json!({ "do": "discard", "files": ["version.txt"] })).await;
        let incoming = ask(json!({ "do": "incoming" })).await;
        assert_eq!(incoming["commits"][0]["subject"], "third");
        assert!(incoming["files"].as_str().unwrap().contains("version.txt"));
        let mut stashing = pull.clone();
        stashing["stash"] = json!(true);
        let (text, end) = network(&app, &id, stashing).await;
        assert_eq!(end.exit, Some(0), "{text}");
        assert_eq!(
            on(
                &server,
                "tail -n 1 public/README.md; cat public/version.txt; git -C public stash list"
            ),
            "local\nv3"
        );

        // History, and a pull undone through the reflog.
        let log = ask(json!({ "do": "log" })).await;
        assert_eq!(log.as_array().unwrap().len(), 3);
        let log = ask(json!({ "do": "log", "file": "README.md" })).await;
        assert_eq!(log[0]["subject"], "initial commit");
        let blame = ask(json!({ "do": "blame", "file": "version.txt" })).await;
        assert_eq!(blame[0]["text"], "v3");
        let compared = ask(json!({ "do": "compare", "from": "v1.0.0", "to": "main" })).await;
        assert_eq!(compared["commits"].as_array().unwrap().len(), 1);
        let reflog = ask(json!({ "do": "reflog" })).await;
        assert!(
            reflog[0]["subject"].as_str().unwrap().starts_with("pull"),
            "{reflog}"
        );
        ask(json!({ "do": "discard", "files": ["README.md"] })).await;
        ask(json!({ "do": "reset", "target": reflog[1]["hash"] })).await;
        assert_eq!(on(&server, "cat public/version.txt"), "v1");

        // Both sides have commits.
        on(
            &server,
            "cd public; echo mine > version.txt; git commit -qam mine",
        );
        let (_, end) = network(&app, &id, pull.clone()).await;
        assert_eq!(failed(&end), "git_diverged", "{end:?}");
        let mut rebase = pull.clone();
        rebase["mode"] = json!("rebase");
        let (_, end) = network(&app, &id, rebase).await;
        assert_eq!(failed(&end), "git_conflict", "{end:?}");
        let status = ask(json!({ "do": "status" })).await;
        assert_eq!(status["unfinished"], "rebase");
        assert_eq!(status["files"][0]["conflict"], true);
        ask(json!({ "do": "abort" })).await;
        ask(json!({ "do": "reset", "target": "origin/main" })).await;

        // Commit chosen files, revert, and check out a version.
        on(&server, "cd public; echo a > a.txt; echo b > b.txt");
        ask(json!({ "do": "commit", "message": "only a", "files": ["a.txt"] })).await;
        let status = ask(json!({ "do": "status" })).await;
        assert_eq!(
            (&status["ahead"], &status["head"]["subject"]),
            (&json!(1), &json!("only a"))
        );
        assert_eq!(status["files"][0]["path"], "b.txt");
        ask(json!({ "do": "revert", "commit": status["head"]["hash"] })).await;
        let shown = ask(json!({ "do": "show", "commit": "HEAD" })).await;
        assert!(shown.as_str().unwrap().contains("Revert"));
        assert_eq!(ask(json!({ "do": "tags" })).await[0]["name"], "v1.0.0");
        ask(json!({ "do": "check_out", "target": "v1.0.0" })).await;
        let status = ask(json!({ "do": "status" })).await;
        assert!(status["branch"].is_null());
        assert_eq!(status["described"], "v1.0.0");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_of_another_user_and_a_password_in_the_address() {
    require_rig!();
    let server = debian().unwrap();
    let git = git_http().unwrap();
    git.trust_on(&server).unwrap();
    server
        .exec_root(&format!(
            "git clone -q {} \"/srv/it's here\"; cd \"/srv/it's here\"; mkdir sub; git config --system --unset-all safe.directory; true",
            git.https_url("public")
        ))
        .unwrap()
        .into_stdout()
        .unwrap();
    let app = App::new();
    let id = app.open(&server, accounts::VYRON).await;
    let status = json!({ "do": "status", "path": "/srv/it's here/sub" });
    assert_eq!(
        code(app.on(&id, "git", status.clone()).await),
        "git_ownership"
    );
    app.ok(
        &id,
        "git",
        json!({ "do": "trust", "path": "/srv/it's here/sub" }),
    )
    .await;
    assert_eq!(app.ok(&id, "git", status).await["root"], "/srv/it's here");

    let alice = add_account(&app, &git, git_accounts::ALICE).await;
    let with_password = git
        .https_url("alpha")
        .replace("https://", "https://old:tok-old-123@");
    prepare(&server, &git, git_accounts::ALICE, "alpha", &with_password);
    let path = "/home/vyron/alpha";
    let status = app
        .ok(&id, "git", json!({ "do": "status", "path": path }))
        .await;
    assert_eq!(status["remote"]["has_password"], true);
    assert!(!status.to_string().contains("tok-old-123"));
    let pull = json!({ "do": "pull", "path": path, "account": alice });
    let (_, end) = network(&app, &id, pull.clone()).await;
    assert_eq!(failed(&end), "git_password_in_url");
    let clean = json!({ "do": "set_remote", "path": path, "url": status["remote"]["url"] });
    app.ok(&id, "git", clean).await;
    let (text, end) = network(&app, &id, pull).await;
    assert_eq!(end.exit, Some(0), "{text}");

    // A server that is locked against changes.
    let locked = app
        .save(&server, accounts::VYRON, json!({ "read_only": true }))
        .await;
    app.connect(&locked).await;
    let fetch = json!({ "kind": "git", "do": "fetch", "path": path, "account": null });
    let error = app.core.open_stream(&locked, fetch, |_| {}).unwrap_err();
    assert_eq!(error.code.as_str(), "server_read_only");
    app.ok(&locked, "git", json!({ "do": "status", "path": path }))
        .await;
}
