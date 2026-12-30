//! Logging in.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use russh::MethodKind;
use russh::client::{AuthResult, Handle, KeyboardInteractiveAuthResponse as Interactive};
use russh::keys::agent::AgentIdentity;
use russh::keys::agent::client::{AgentClient, AgentStream};
use russh::keys::{HashAlg, PrivateKey, PrivateKeyWithHashAlg, PublicKey};
use serde::Serialize;

use super::connect::{Client, Report};
use crate::error::{Error, ErrorCode, Result};
use crate::secret::Secret;
use crate::store::Auth;

/// One question of the server, or of VYRON for a password that is not saved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Prompt {
    pub text: String,
    /// Whether the answer may be shown while typing.
    pub echo: bool,
}

/// Asks the user while a login is running.
pub trait Questions: Send + Sync {
    /// One answer per prompt, or `None` when the user cancelled.
    fn ask<'a>(
        &'a self,
        title: &'a str,
        prompts: &'a [Prompt],
    ) -> Pin<Box<dyn Future<Output = Option<Vec<Secret>>> + Send + 'a>>;

    /// A password or passphrase that is not saved. `text` names it and the server, so an
    /// implementation can remember the answer for the next attempt.
    fn missing<'a>(
        &'a self,
        text: &'a str,
    ) -> Pin<Box<dyn Future<Output = Option<Secret>> + Send + 'a>> {
        Box::pin(async move {
            let prompt = Prompt {
                text: text.to_owned(),
                echo: false,
            };
            self.ask("Login", &[prompt]).await?.pop()
        })
    }
}

fn cancelled() -> Error {
    Error::new(ErrorCode::Cancelled, "The login was cancelled.")
}

fn lost(error: impl std::fmt::Display) -> Error {
    Error::new(
        ErrorCode::Disconnected,
        "The server closed the connection during the login.",
    )
    .with_detail(error.to_string())
}

fn refused(report: &Report) -> Error {
    let error = Error::new(ErrorCode::AuthFailed, "The server refused the login.")
        .with_hint("Check the user name and the password or key.");
    if report.accepted_methods.is_empty() {
        error
    } else {
        error.with_detail(format!(
            "The server accepts: {}",
            report.accepted_methods.join(", ")
        ))
    }
}

/// Reads a private key in any supported format.
///
/// # Errors
/// Says whether the passphrase is missing or wrong, or the text is no key.
pub(crate) fn read_key(key: &Secret, passphrase: Option<&Secret>) -> Result<PrivateKey> {
    let passphrase = passphrase
        .map(Secret::expose)
        .filter(|text| !text.is_empty());
    russh::keys::decode_secret_key(key.expose(), passphrase).map_err(|error| {
        // The library's text is kept out: it could quote the key.
        let encrypted = matches!(error, russh::keys::Error::KeyIsEncrypted);
        match (encrypted, passphrase) {
            (true, None) => Error::invalid_input("The private key needs its passphrase."),
            (_, Some(_)) => {
                Error::invalid_input("The private key could not be opened with this passphrase.")
            }
            _ => Error::invalid_input("This is not a private key VYRON can read.")
                .with_hint("Use a key in OpenSSH, PEM or PuTTY format, not the .pub file."),
        }
    })
}

/// What happened to one attempt.
enum Step {
    Done,
    /// Accepted, but the server wants another method as well.
    More,
    Refused,
}

struct Login<'a> {
    handle: &'a mut Handle<Client>,
    username: &'a str,
    questions: &'a dyn Questions,
    report: &'a mut Report,
}

pub(super) async fn log_in(
    handle: &mut Handle<Client>,
    username: &str,
    auth: &Auth,
    questions: &dyn Questions,
    report: &mut Report,
) -> Result<()> {
    let mut login = Login {
        handle,
        username,
        questions,
        report,
    };
    let mut step = match auth {
        Auth::Password { password } => login.password(password.as_ref()).await?,
        Auth::Key {
            private_key,
            passphrase,
        } => {
            let mut passphrase = passphrase.clone();
            if passphrase.is_none() && needs_passphrase(private_key) {
                passphrase = Some(login.missing("Passphrase of the key for").await?);
            }
            let key = read_key(private_key, passphrase.as_ref())?;
            login.key(key).await?
        }
        Auth::Agent => login.agent().await?,
        Auth::Interactive => login.interactive(None).await?,
    };
    // Second factors. Bounded, so that a strange server cannot keep us here.
    for _ in 0..3 {
        if !matches!(step, Step::More) {
            break;
        }
        step = if login.server_accepts(MethodKind::KeyboardInteractive) {
            login.interactive(None).await?
        } else if login.server_accepts(MethodKind::Password) {
            login.password(None).await?
        } else {
            Step::Refused
        };
    }
    match step {
        Step::Done => Ok(()),
        _ => Err(refused(login.report)),
    }
}

impl Login<'_> {
    fn server_accepts(&self, method: MethodKind) -> bool {
        let name: &str = (&method).into();
        self.report
            .accepted_methods
            .iter()
            .any(|accepted| accepted == name)
    }

    fn note(&mut self, methods: &russh::MethodSet, partial: bool) -> Step {
        self.report.accepted_methods = methods
            .iter()
            .map(|method| <&str>::from(method).to_owned())
            .collect();
        if partial { Step::More } else { Step::Refused }
    }

    fn step(&mut self, result: &AuthResult) -> Step {
        match result {
            AuthResult::Success => Step::Done,
            AuthResult::Failure {
                remaining_methods,
                partial_success,
            } => self.note(remaining_methods, *partial_success),
        }
    }

    async fn ask(&self, title: &str, prompts: &[Prompt]) -> Result<Vec<Secret>> {
        let answers = self
            .questions
            .ask(title, prompts)
            .await
            .ok_or_else(cancelled)?;
        if answers.len() == prompts.len() {
            Ok(answers)
        } else {
            Err(cancelled())
        }
    }

    async fn missing(&self, what: &str) -> Result<Secret> {
        let text = format!("{what} {}@{}", self.username, self.report.host);
        self.questions.missing(&text).await.ok_or_else(cancelled)
    }

    async fn password(&mut self, saved: Option<&Secret>) -> Result<Step> {
        let password = if let Some(password) = saved {
            password.clone()
        } else {
            self.missing("Password for").await?
        };
        self.report.tried.push("password");
        let result = self
            .handle
            .authenticate_password(self.username, password.expose())
            .await
            .map_err(lost)?;
        let step = self.step(&result);
        // Many servers offer passwords only as a question of the interactive method.
        if matches!(step, Step::Refused) && self.server_accepts(MethodKind::KeyboardInteractive) {
            return self.interactive(Some(password)).await;
        }
        Ok(step)
    }

    /// `password` answers the first hidden question, once.
    async fn interactive(&mut self, mut password: Option<Secret>) -> Result<Step> {
        self.report.tried.push("keyboard-interactive");
        let had_password = password.is_some();
        let mut asked_user = false;
        let mut response = self
            .handle
            .authenticate_keyboard_interactive_start(self.username, None::<String>)
            .await
            .map_err(lost)?;
        // Bounded for the same reason as above.
        for _ in 0..20 {
            let (name, instructions, prompts) = match response {
                Interactive::Success => return Ok(Step::Done),
                Interactive::Failure {
                    remaining_methods,
                    partial_success,
                } => {
                    return Ok(self.note(&remaining_methods, partial_success));
                }
                Interactive::InfoRequest {
                    name,
                    instructions,
                    prompts,
                } => (name, instructions, prompts),
            };
            let answers = match prompts.as_slice() {
                [] => Vec::new(),
                [only] if !only.echo && password.is_some() => password.take().into_iter().collect(),
                // The saved password was wrong: asking the user here would look like a new
                // question, although the server only repeats the old one.
                [only]
                    if had_password
                        && !asked_user
                        && only.prompt.to_lowercase().contains("password") =>
                {
                    return Ok(Step::Refused);
                }
                _ => {
                    asked_user = true;
                    let title = [name.as_str(), instructions.as_str()]
                        .into_iter()
                        .find(|text| !text.trim().is_empty())
                        .unwrap_or("The server asks")
                        .to_owned();
                    let prompts: Vec<Prompt> = prompts
                        .into_iter()
                        .map(|prompt| Prompt {
                            text: prompt.prompt,
                            echo: prompt.echo,
                        })
                        .collect();
                    self.ask(&title, &prompts).await?
                }
            };
            let answers = answers
                .iter()
                .map(|answer| answer.expose().to_owned())
                .collect();
            response = self
                .handle
                .authenticate_keyboard_interactive_respond(answers)
                .await
                .map_err(lost)?;
        }
        Ok(Step::Refused)
    }

    /// The signature hash for RSA keys; other keys have none.
    async fn rsa_hash(&self, key: &PublicKey) -> Result<Option<HashAlg>> {
        if !key.algorithm().is_rsa() {
            return Ok(None);
        }
        // Without an answer from the server, SHA-256 is the safe choice: never SHA-1.
        let best = self.handle.best_supported_rsa_hash().await.map_err(lost)?;
        Ok(best.flatten().or(Some(HashAlg::Sha256)))
    }

    async fn key(&mut self, key: PrivateKey) -> Result<Step> {
        self.report.tried.push("publickey");
        let hash = self.rsa_hash(key.public_key()).await?;
        let key = PrivateKeyWithHashAlg::new(Arc::new(key), hash);
        let result = self
            .handle
            .authenticate_publickey(self.username, key)
            .await
            .map_err(lost)?;
        Ok(self.step(&result))
    }

    async fn agent(&mut self) -> Result<Step> {
        self.report.tried.push("agent");
        let unavailable = |error: russh::keys::Error| {
            Error::new(
                ErrorCode::AuthFailed,
                "No SSH agent is running on this computer.",
            )
            .with_hint("Start the agent and add your key, or choose another login method.")
            .with_detail(error.to_string())
        };
        let mut agent = connect_agent().await.map_err(unavailable)?;
        let identities = agent.request_identities().await.map_err(unavailable)?;
        if identities.is_empty() {
            return Err(
                Error::new(ErrorCode::AuthFailed, "The SSH agent holds no key.")
                    .with_hint("Add one with ssh-add."),
            );
        }
        for identity in identities {
            let AgentIdentity::PublicKey { key, .. } = identity else {
                continue;
            };
            let hash = self.rsa_hash(&key).await?;
            let result = self
                .handle
                .authenticate_publickey_with(self.username, key, hash, &mut agent)
                .await
                .map_err(|error| lost(format!("{error:?}")))?;
            match self.step(&result) {
                Step::Refused => {}
                step => return Ok(step),
            }
        }
        Ok(Step::Refused)
    }
}

type Agent = AgentClient<Box<dyn AgentStream + Send + Unpin>>;

#[cfg(unix)]
async fn connect_agent() -> std::result::Result<Agent, russh::keys::Error> {
    Ok(AgentClient::connect_env().await?.dynamic())
}

#[cfg(windows)]
async fn connect_agent() -> std::result::Result<Agent, russh::keys::Error> {
    if let Ok(agent) = AgentClient::connect_named_pipe(r"\\.\pipe\openssh-ssh-agent").await {
        return Ok(agent.dynamic());
    }
    Ok(AgentClient::connect_pageant().await?.dynamic())
}

/// A new Ed25519 key pair: the private key in OpenSSH format, and the line for
/// `authorized_keys`.
pub(crate) fn generate_key(comment: &str) -> Result<(Secret, String)> {
    let failed = |_| Error::internal("The key could not be created.");
    let mut seed = zeroize::Zeroizing::new([0_u8; 32]);
    getrandom::fill(&mut *seed).map_err(|_| Error::internal("No random numbers available."))?;
    let pair = russh::keys::ssh_key::private::Ed25519Keypair::from_seed(&seed);
    let key = PrivateKey::new(pair.into(), comment).map_err(failed)?;
    let private = key
        .to_openssh(russh::keys::ssh_key::LineEnding::LF)
        .map_err(failed)?;
    let public = key.public_key().to_openssh().map_err(failed)?;
    Ok((Secret::new(private.as_str()), public))
}

/// Whether this key can only be used after asking for its passphrase.
pub(crate) fn needs_passphrase(key: &Secret) -> bool {
    matches!(
        russh::keys::decode_secret_key(key.expose(), None),
        Err(russh::keys::Error::KeyIsEncrypted)
    )
}
