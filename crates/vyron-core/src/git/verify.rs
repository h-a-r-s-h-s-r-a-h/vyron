//! Asking a git host who a token belongs to. The only request VYRON sends to somebody else's
//! computer; it can be switched off in the settings.

use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::Value;

use crate::error::{Error, ErrorCode, Result};
use crate::store::{GitAccount, GitAuth};

const MAX_ANSWER: usize = 512 * 1024;

pub struct Owner {
    pub login: String,
    pub avatar: Option<String>,
}

/// What kind of login the host wants, and where it tells who is logged in.
fn endpoint(host: &str) -> (Vec<String>, &'static str) {
    match host {
        "github.com" => (vec!["https://api.github.com/user".into()], "bearer"),
        "bitbucket.org" => (vec!["https://api.bitbucket.org/2.0/user".into()], "basic"),
        // Self-hosted: GitLab, then Gitea and Forgejo, then GitHub Enterprise.
        _ => (
            ["api/v4/user", "api/v1/user", "api/v3/user"]
                .map(|path| format!("https://{host}/{path}"))
                .to_vec(),
            "bearer",
        ),
    }
}

fn unreachable(error: &reqwest::Error) -> Error {
    Error::new(ErrorCode::Unreachable, "The git host could not be reached.")
        .with_hint("The account can be saved without checking it.")
        // The address holds no secret, the token travels in a header.
        .with_detail(error.to_string())
}

async fn body(mut response: reqwest::Response) -> Option<Vec<u8>> {
    let mut all = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if all.len() + chunk.len() > MAX_ANSWER {
            return None;
        }
        all.extend_from_slice(&chunk);
    }
    Some(all)
}

async fn picture(client: &reqwest::Client, address: &str) -> Option<String> {
    if !address.starts_with("https://") {
        return None;
    }
    let response = client.get(address).send().await.ok()?;
    let kind = response
        .headers()
        .get("content-type")?
        .to_str()
        .ok()?
        .split(';')
        .next()?
        .to_owned();
    if !matches!(
        kind.as_str(),
        "image/png" | "image/jpeg" | "image/gif" | "image/webp"
    ) {
        return None;
    }
    let bytes = body(response).await?;
    Some(format!("data:{kind};base64,{}", STANDARD.encode(bytes)))
}

/// Asks the first of `addresses` that knows the question.
async fn ask(addresses: &[String], style: &str, account: &GitAccount) -> Result<Owner> {
    let GitAuth::Token { token } = &account.auth else {
        return Err(Error::invalid_input("Only tokens can be checked."));
    };
    let client = reqwest::Client::builder()
        .user_agent("VYRON")
        .timeout(Duration::from_secs(15))
        // A redirect could carry the token to another host.
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|error| unreachable(&error))?;
    for address in addresses {
        let request = client.get(address);
        let request = if style == "basic" {
            request.basic_auth(&account.username, Some(token.expose()))
        } else {
            request.bearer_auth(token.expose())
        };
        let response = request.send().await.map_err(|error| unreachable(&error))?;
        let status = response.status().as_u16();
        if matches!(status, 401 | 403) {
            return Err(
                Error::new(ErrorCode::GitAuth, "The host does not accept this token.")
                    .with_hint("Check that it was copied completely and has not expired."),
            );
        }
        if status != 200 {
            continue;
        }
        let Some(answer) = body(response)
            .await
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        else {
            continue;
        };
        let text = |pointer: &str| answer.pointer(pointer).and_then(Value::as_str);
        let Some(login) = text("/login").or_else(|| text("/username")) else {
            continue;
        };
        let avatar = match text("/avatar_url").or_else(|| text("/links/avatar/href")) {
            Some(address) => picture(&client, address).await,
            None => None,
        };
        return Ok(Owner {
            login: login.to_owned(),
            avatar,
        });
    }
    Err(Error::new(
        ErrorCode::Remote,
        "The host did not say who this token belongs to.",
    )
    .with_hint("The account can be saved without checking it."))
}

pub async fn owner(account: &GitAccount) -> Result<Owner> {
    let (addresses, style) = endpoint(&account.host);
    ask(&addresses, style, account).await
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;
    use crate::secret::Secret;

    /// Answers each request from a list, and returns what it was asked.
    async fn host(
        answers: &'static [(&'static str, &'static str)],
    ) -> (String, tokio::task::JoinHandle<Vec<String>>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let task = tokio::spawn(async move {
            let mut asked = Vec::new();
            for (status, text) in answers {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut buffer = vec![0; 4096];
                let length = stream.read(&mut buffer).await.unwrap();
                asked.push(String::from_utf8_lossy(&buffer[..length]).to_lowercase());
                let answer = format!(
                    "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{text}",
                    text.len()
                );
                stream.write_all(answer.as_bytes()).await.unwrap();
            }
            asked
        });
        (address, task)
    }

    fn account() -> GitAccount {
        GitAccount {
            id: String::new(),
            label: "x".into(),
            host: "host".into(),
            username: "me".into(),
            auth: GitAuth::Token {
                token: Secret::new("tok-1"),
            },
            login: None,
            avatar: None,
        }
    }

    #[tokio::test]
    async fn the_owner_is_found_on_the_first_address_that_knows_it() {
        let (base, asked) =
            host(&[("404 Not Found", ""), ("200 OK", r#"{"username":"octo"}"#)]).await;
        let addresses = [format!("{base}/one"), format!("{base}/two")];
        let owner = ask(&addresses, "bearer", &account()).await.unwrap();
        assert_eq!(owner.login, "octo");
        let asked = asked.await.unwrap();
        assert!(asked[1].contains("get /two") && asked[1].contains("authorization: bearer tok-1"));
    }

    #[tokio::test]
    async fn refused_tokens_and_redirects() {
        let (base, _task) = host(&[("401 Unauthorized", "")]).await;
        let error = ask(&[base], "basic", &account()).await.err().unwrap();
        assert_eq!(error.code, ErrorCode::GitAuth);
        let (base, asked) = host(&[("302 Found\r\nlocation: http://127.0.0.1:9/", "")]).await;
        assert!(ask(&[base], "bearer", &account()).await.is_err());
        assert_eq!(asked.await.unwrap().len(), 1);
    }
}
