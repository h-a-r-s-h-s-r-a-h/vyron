//! Logs in to a started Adminer, so that its window opens on the tables.
//!
//! The password goes through the tunnel into the login form of Adminer, as a browser would send
//! it. The window only gets the cookies of the session: neither it nor the interface sees the
//! password.

use std::collections::BTreeMap;
use std::time::Duration;

use reqwest::header::{CONTENT_TYPE, COOKIE, LOCATION, SET_COOKIE};
use reqwest::{Client, Response, Url};

use super::work;
use crate::core::{Session, resolve};
use crate::docker::Place;
use crate::error::{Error, ErrorCode, Result};
use crate::secret::Secret;
use crate::store::{Auth, Database, DatabaseLogin, Engine};

/// A user and a password to try.
pub(super) struct Key {
    pub username: String,
    pub password: Secret,
    /// It is the login of the server, not one of the database.
    pub of_server: bool,
}

/// What a window needs to be logged in.
#[derive(Clone)]
pub(super) struct Pass {
    pub url: String,
    pub cookies: Vec<(String, String)>,
}

fn is_here(database: &Database) -> bool {
    database.container.is_empty()
        && matches!(database.host.as_str(), "127.0.0.1" | "localhost" | "::1")
}

/// The logins that may fit, the best one first.
pub(super) async fn keys(session: &Session, database: &Database, place: Place) -> Result<Vec<Key>> {
    let mut keys = Vec::new();
    match &database.login {
        DatabaseLogin::Password {
            username,
            password: Some(password),
        } if !password.is_empty() => keys.push(Key {
            username: username.clone(),
            password: password.clone(),
            of_server: false,
        }),
        DatabaseLogin::Container => {
            let (username, password) = work::login_of_container(session, database, place).await?;
            if !password.is_empty() {
                keys.push(Key {
                    username,
                    password,
                    of_server: false,
                });
            }
        }
        _ => {}
    }
    // Many use one login for both. It goes nowhere but to the server it belongs to.
    if keys.is_empty() && is_here(database) {
        let server = session.server();
        let target = session.core.data(|data| resolve(data, &server, 0))??;
        if let Auth::Password {
            password: Some(password),
        } = target.auth
            && !password.is_empty()
        {
            keys.push(Key {
                username: target.username,
                password,
                of_server: true,
            });
        }
    }
    Ok(keys)
}

pub(super) fn refused() -> Error {
    Error::new(
        ErrorCode::AuthFailed,
        "The database did not accept the login.",
    )
    .with_hint("Enter a user of the database with a password. VYRON remembers it.")
}

fn failed(error: &reqwest::Error) -> Error {
    Error::new(ErrorCode::Remote, "Adminer did not answer as expected.")
        .with_detail(error.to_string())
}

#[derive(Default)]
struct Cookies(BTreeMap<String, String>);

impl Cookies {
    fn keep(&mut self, response: &Response) {
        for header in response.headers().get_all(SET_COOKIE) {
            let pair = header.to_str().ok().and_then(|text| {
                let (name, value) = text.split(';').next()?.split_once('=')?;
                Some((name.trim().to_owned(), value.trim().to_owned()))
            });
            if let Some((name, value)) = pair {
                self.0.insert(name, value);
            }
        }
    }

    fn header(&self) -> String {
        let pairs: Vec<_> = self
            .0
            .iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect();
        pairs.join("; ")
    }
}

/// The hidden value that has to come back with the form.
fn token(page: &str) -> Option<&str> {
    let field = page.split_once("name='token' value='")?.1;
    field.split('\'').next()
}

/// Fills in the form at `url`. `None` when the database refuses.
pub(super) async fn sign_in(url: &str, database: &Database, key: &Key) -> Result<Option<Pass>> {
    let client = Client::builder()
        // The tunnel is on this computer.
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|error| failed(&error))?;
    let url = Url::parse(url).map_err(|_| Error::internal("The address could not be read."))?;
    let mut cookies = Cookies::default();

    let form = client
        .get(url.clone())
        .send()
        .await
        .map_err(|error| failed(&error))?;
    cookies.keep(&form);
    let form = form.text().await.map_err(|error| failed(&error))?;
    let token = token(&form)
        .ok_or_else(|| Error::new(ErrorCode::Remote, "Adminer did not answer as expected."))?;

    let driver = match database.engine {
        Engine::Postgres => "pgsql",
        _ => "server",
    };
    let place = format!("{}:{}", database.host, database.port);
    let mut fields = Url::parse("form:/").map_err(|_| Error::internal("No form."))?;
    fields.query_pairs_mut().extend_pairs([
        ("token", token),
        ("auth[driver]", driver),
        ("auth[server]", &place),
        ("auth[username]", &key.username),
        ("auth[password]", key.password.expose()),
        ("auth[db]", ""),
    ]);
    let answer = client
        .post(url.clone())
        .header(COOKIE, cookies.header())
        .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(fields.query().unwrap_or_default().to_owned())
        .send()
        .await
        .map_err(|error| failed(&error))?;
    cookies.keep(&answer);
    let next = answer
        .headers()
        .get(LOCATION)
        .and_then(|header| header.to_str().ok())
        .and_then(|place| url.join(place).ok());
    let Some(next) = next.filter(|next| next.origin() == url.origin()) else {
        return Ok(None);
    };

    let inside = client
        .get(next.clone())
        .header(COOKIE, cookies.header())
        .send()
        .await
        .map_err(|error| failed(&error))?;
    cookies.keep(&inside);
    let page = inside.text().await.map_err(|error| failed(&error))?;
    if page.contains("auth[password]") {
        return Ok(None);
    }
    Ok(Some(Pass {
        url: next.into(),
        cookies: cookies.0.into_iter().collect(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_token_of_the_form_is_found() {
        let page = "<input type='hidden' name='token' value='12:34'>";
        assert_eq!(token(page), Some("12:34"));
        assert_eq!(token("<p>nothing"), None);
    }
}
