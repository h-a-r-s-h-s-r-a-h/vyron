//! Removes known secrets from text before it is stored or shown.

use crate::secret::Secret;
use crate::ssh::quote;
use crate::store::{Auth, Data, DatabaseLogin, GitAuth, Login, Sudo};

/// Shorter secrets are not searched for: they would blank out ordinary text.
const MIN_LENGTH: usize = 4;
const MASK: &str = "[secret]";

#[derive(Debug, Clone, Default)]
pub struct Redactor(Vec<Secret>);

impl Redactor {
    /// Everything secret in the vault.
    #[must_use]
    pub fn from_data(data: &Data) -> Self {
        let mut all = Self::default();
        let mut auth = |auth: &Auth| match auth {
            Auth::Password { password } => all.add_optional(password.as_ref()),
            Auth::Key {
                private_key,
                passphrase,
            } => {
                all.add(private_key);
                all.add_optional(passphrase.as_ref());
            }
            Auth::Agent | Auth::Interactive => {}
        };
        for identity in &data.identities {
            auth(&identity.auth);
        }
        for server in &data.servers {
            if let Login::Own { auth: own, .. } = &server.login {
                auth(own);
            }
        }
        for server in &data.servers {
            if let Sudo::Saved { password } = &server.sudo {
                all.add(password);
            }
        }
        for account in &data.git_accounts {
            match &account.auth {
                GitAuth::Token { token } => all.add(token),
                GitAuth::Key {
                    private_key,
                    passphrase,
                } => {
                    all.add(private_key);
                    all.add_optional(passphrase.as_ref());
                }
            }
        }
        for database in &data.databases {
            if let DatabaseLogin::Password { password, .. } = &database.login {
                all.add_optional(password.as_ref());
            }
        }
        all.add_optional(data.history_key.as_ref());
        all
    }

    fn add_optional(&mut self, secret: Option<&Secret>) {
        if let Some(secret) = secret {
            self.add(secret);
        }
    }

    /// Adds a secret in the forms in which it can appear in a script.
    pub fn add(&mut self, secret: &Secret) {
        let text = secret.expose().trim_end_matches('\n');
        if text.len() < MIN_LENGTH || self.0.iter().any(|known| known.expose() == text) {
            return;
        }
        if let Some(quoted) = quote(text)
            .ok()
            .and_then(|word| String::from_utf8(word).ok())
            .filter(|word| word.len() != text.len() + 2)
        {
            self.0
                .push(Secret::new(quoted.trim_matches('\'').to_owned()));
        }
        self.0.push(Secret::new(text));
        // The longest first, so that a secret containing another one disappears whole.
        self.0
            .sort_by_key(|secret| std::cmp::Reverse(secret.expose().len()));
    }

    #[must_use]
    pub fn clean(&self, text: &str) -> String {
        self.0.iter().fold(text.to_owned(), |text, secret| {
            if text.contains(secret.expose()) {
                text.replace(secret.expose(), MASK)
            } else {
                text
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_disappear_also_when_quoted() {
        let mut redactor = Redactor::default();
        redactor.add(&Secret::new("it's-secret"));
        redactor.add(&Secret::new("abc"));
        let word = String::from_utf8(quote("it's-secret").unwrap()).unwrap();
        let cleaned = redactor.clean(&format!("a {word} b it's-secret c abc"));
        assert_eq!(cleaned, "a '[secret]' b [secret] c abc");
    }
}
