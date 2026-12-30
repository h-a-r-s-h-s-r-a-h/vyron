use super::*;
use crate::store::{
    Auth, Database, DatabaseLogin, Engine, GitAccount, GitAuth, Identity, Login, Server, hide,
};

/// A new kind of secret must be added to the hidden fields, the redaction and this test.
#[test]
fn every_secret_is_hidden_and_redacted() {
    let marked = |n: u8| Some(Secret::new(format!("SENTINEL-{n}")));
    let auths = [
        Auth::Password {
            password: marked(1),
        },
        Auth::Key {
            private_key: marked(2).unwrap(),
            passphrase: marked(3),
        },
    ];
    let mut data = Data {
        history_key: marked(5),
        ..Data::default()
    };
    for auth in auths {
        data.identities.push(Identity {
            id: "i".into(),
            label: "l".into(),
            username: "u".into(),
            auth: auth.clone(),
        });
        let mut server: Server = read(serde_json::json!({
            "id": "s", "name": "n", "host": "h", "port": 22,
            "login": { "kind": "identity", "id": "i" },
            "sudo": { "kind": "saved", "password": "SENTINEL-4" },
        }))
        .unwrap();
        server.login = Login::Own {
            username: "u".into(),
            auth,
        };
        data.servers.push(server);
    }
    for auth in [
        GitAuth::Token {
            token: marked(6).unwrap(),
        },
        GitAuth::Key {
            private_key: marked(7).unwrap(),
            passphrase: marked(8),
        },
    ] {
        data.git_accounts.push(GitAccount {
            id: "g".into(),
            label: "l".into(),
            host: "h".into(),
            username: "u".into(),
            auth,
            login: None,
            avatar: None,
        });
    }
    data.databases.push(Database {
        id: "d".into(),
        server: "s".into(),
        name: "n".into(),
        engine: Engine::Mysql,
        container: String::new(),
        host: "h".into(),
        port: 1,
        login: DatabaseLogin::Password {
            username: "u".into(),
            password: marked(9),
        },
    });
    let shown = hide(&data).unwrap().to_string();
    assert!(!shown.contains("SENTINEL"), "{shown}");
    let everything = serde_json::to_string(&data).unwrap();
    let cleaned = Redactor::from_data(&data).clean(&everything);
    assert!(!cleaned.contains("SENTINEL"), "{cleaned}");
}
