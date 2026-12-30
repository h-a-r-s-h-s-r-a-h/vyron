//! Building the text that runs on a server.
//!
//! [`quote`] is the only function in VYRON that turns a value into shell text, and
//! [`Script`] is the only way to build a command. Its parts are either literals from our own
//! source (`&'static str`, checked by the compiler) or quoted values, so a value can never
//! become a command.

use std::fmt;

use zeroize::Zeroizing;

use super::exec::Shell;
use crate::error::{Error, Result};
use crate::secret::Secret;

/// Turns any bytes into one shell word: single quotes around it, `'` written as `'\''`.
///
/// # Errors
/// A NUL byte cannot be passed to a program and is refused.
pub fn quote(value: impl AsRef<[u8]>) -> Result<Vec<u8>> {
    let value = value.as_ref();
    let mut out = Vec::with_capacity(value.len() + 2);
    out.push(b'\'');
    for &byte in value {
        match byte {
            0 => return Err(Error::invalid_input("A value contains a NUL character.")),
            b'\'' => out.extend_from_slice(br"'\''"),
            _ => out.push(byte),
        }
    }
    out.push(b'\'');
    Ok(out)
}

/// One shell word for a command that the user reads and edits: quoted only where it has to be.
/// A value with a NUL character becomes an empty word.
pub(crate) fn shown_word(value: &str) -> String {
    let plain =
        |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/' | '@' | ':');
    if !value.is_empty() && !value.starts_with('-') && value.chars().all(plain) {
        return value.to_owned();
    }
    quote(value).map_or_else(
        |_| "''".to_owned(),
        |word| String::from_utf8_lossy(&word).into_owned(),
    )
}

/// The status a script ends with when `sudo` refused the password.
pub(super) const SUDO_REFUSED: i32 = 97;

/// Marks where the script starts in what is sent through `sudo`.
const MARK: &str = "--vyron-script--";

/// Marks the end of the script when data for it follows.
pub(super) const DATA_MARK: &str = "--vyron-data--";

/// The same for a script inside a script. One mark for both would end the outer one too early.
const INNER_DATA_MARK: &str = "--vyron-inner-data--";

/// Reads a script line by line up to the mark, so that the rest of the input is left for it.
/// `sh -s` would swallow the beginning of the data. Runs nothing when the mark never comes.
const READ_SCRIPT: [&str; 2] = [
    "script=
while :; do
  IFS= read -r line || exit 1
  [ \"$line\" = ",
    " ] && break
  script=\"$script$line
\"
done
eval \"$script\"",
];

/// Shell text under construction. Wiped from memory when dropped, because values may be secret.
#[derive(Clone, Default)]
pub struct Script(Zeroizing<Vec<u8>>);

impl fmt::Debug for Script {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Script({} bytes)", self.0.len())
    }
}

impl Script {
    /// Starts with a literal.
    #[must_use]
    pub fn new(text: &'static str) -> Self {
        Self::default().text(text)
    }

    /// A script the user wrote (a project command, a snippet): it is theirs to run as it is.
    #[must_use]
    pub fn written_by_user(text: &str) -> Self {
        Self::default().push(text.as_bytes())
    }

    fn push(mut self, bytes: &[u8]) -> Self {
        self.0.extend_from_slice(bytes);
        self
    }

    /// The text of the script, for the activity log. Redact it before it is stored.
    pub(crate) fn to_text(&self) -> Zeroizing<String> {
        Zeroizing::new(String::from_utf8_lossy(&self.0).into_owned())
    }

    /// Adds a finished script.
    #[must_use]
    pub fn then(self, script: &Self) -> Self {
        self.push(&script.0)
    }

    /// Adds a number.
    #[must_use]
    pub fn number(self, number: impl Into<i64>) -> Self {
        self.push(number.into().to_string().as_bytes())
    }

    /// Adds each value as a quoted word, with a space before each.
    ///
    /// # Errors
    /// When a value contains a NUL character.
    pub fn args<T: AsRef<[u8]>>(self, values: impl IntoIterator<Item = T>) -> Result<Self> {
        values
            .into_iter()
            .try_fold(self, |script, value| script.text(" ").arg(value))
    }

    /// Sets a shell variable for the rest of the script.
    ///
    /// # Errors
    /// When the value contains a NUL character.
    pub fn set(self, name: &'static str, value: impl AsRef<[u8]>) -> Result<Self> {
        Ok(self.text(name).text("=").arg(value)?.text("\n"))
    }

    /// Makes the values the positional parameters: `for p; do … "$p" … done`.
    ///
    /// # Errors
    /// When a value contains a NUL character.
    pub fn list<T: AsRef<[u8]>>(self, values: impl IntoIterator<Item = T>) -> Result<Self> {
        Ok(self.text("set --").args(values)?.text("\n"))
    }

    /// Adds a literal.
    #[must_use]
    pub fn text(self, text: &'static str) -> Self {
        self.push(text.as_bytes())
    }

    /// Adds a value as one quoted word.
    ///
    /// # Errors
    /// When the value contains a NUL character.
    pub fn arg(self, value: impl AsRef<[u8]>) -> Result<Self> {
        let word = Zeroizing::new(quote(value)?);
        Ok(self.push(&word))
    }

    /// Adds a whole script as one quoted word.
    fn script(self, script: &Self) -> Result<Self> {
        self.arg(&*script.0)
    }

    /// Runs this script in a folder.
    ///
    /// # Errors
    /// When the path contains a NUL character.
    pub fn in_folder(self, path: impl AsRef<[u8]>) -> Result<Self> {
        // CDPATH could send a relative path somewhere else.
        Ok(Self::new("unset CDPATH; cd -- ")
            .arg(path)?
            .text(" || exit 1\n")
            .push(&self.0))
    }

    /// Sets an environment variable for this script.
    ///
    /// # Errors
    /// When the value contains a NUL character.
    pub fn with_env(self, name: &'static str, value: impl AsRef<[u8]>) -> Result<Self> {
        let assignment = Self::new(name).text("=").arg(value)?;
        Ok(assignment
            .text("; export ")
            .text(name)
            .text("\n")
            .push(&self.0))
    }

    /// What is sent to `sh -s`. The braces make the shell read everything before it runs
    /// anything, so a connection that breaks half way runs nothing, and commands cannot
    /// swallow the rest of the script as their input.
    pub(super) fn for_stdin(&self) -> Zeroizing<Vec<u8>> {
        Self::new("{\n").push(&self.0).text("\n} </dev/null\n").0
    }

    /// What is sent to [`Self::receiver`].
    pub(super) fn sent(&self, mark: Option<&'static str>) -> Zeroizing<Vec<u8>> {
        if let Some(mark) = mark {
            let script = self.clone().text("\n").text(mark).text("\n");
            script.0
        } else {
            self.for_stdin()
        }
    }

    /// The program that takes a script from its standard input. Always the same text.
    ///
    /// # Errors
    /// Never.
    pub(super) fn receiver(mark: Option<&'static str>) -> Result<Self> {
        if let Some(mark) = mark {
            let [before, after] = READ_SCRIPT;
            Self::new("sh -c ").script(&Self::new(before).text(mark).text(after))
        } else {
            Ok(Self::new("sh -s"))
        }
    }

    pub(super) fn for_command_line(&self) -> Vec<u8> {
        self.0.to_vec()
    }

    /// Runs this script as root without a password.
    ///
    /// # Errors
    /// When the script contains a NUL character.
    pub(super) fn with_sudo(&self, with_data: bool) -> Result<Self> {
        let mark = with_data.then_some(INNER_DATA_MARK);
        let inner = Self::default().push(&self.sent(mark));
        Ok(Self::new("{ printf %s ")
            .script(&inner)?
            .text(if with_data { "; cat; }" } else { "; }" })
            .text(" | sudo -n -- ")
            .then(&Self::receiver(mark)?))
    }

    /// Runs this script as root. Neither the password nor the script appears in the argument
    /// list of a program (`printf` is part of the shell).
    ///
    /// The password is checked once first: given three wrong lines, `sudo` would count three
    /// failed logins, and some servers lock the account for that. `sudo` may also not read the
    /// password at all (it remembers the check), so everything up to the mark is skipped.
    ///
    /// # Errors
    /// When the password or the script contains a NUL character.
    pub(super) fn with_sudo_password(&self, password: &Secret, with_data: bool) -> Result<Self> {
        if password.expose().contains('\n') {
            return Err(Error::invalid_input("The sudo password must be one line."));
        }
        let mark = with_data.then_some(INNER_DATA_MARK);
        let inner = Self::default().push(&self.sent(mark));
        let reader = Self::new("while IFS= read -r line; do [ \"$line\" = ")
            .text(MARK)
            .text(" ] && exec ")
            .then(&Self::receiver(mark)?)
            .text("; done; exit 1");
        Self::new("p=")
            .arg(password.expose())?
            .text("\nif ! printf '%s\\n' \"$p\" | sudo -S -p '' -v >/dev/null 2>&1; then exit 97; fi\n")
            .text("{ printf '%s\\n' \"$p\" ")
            .text(MARK)
            .text("; printf %s ")
            .script(&inner)?
            .text(if with_data { "; cat" } else { "" })
            .text("; } | sudo -S -p '' -- sh -c ")
            .script(&reader)
    }

    /// The command line for a terminal.
    ///
    /// # Errors
    /// When the script or shell contains a NUL character.
    pub(super) fn for_terminal(&self, shell: Shell<'_>) -> Result<Vec<u8>> {
        let shell = match shell {
            Shell::Plain => return Ok(Self::new("exec sh -c ").script(self)?.0.to_vec()),
            Shell::Login(shell) => shell,
        };
        let start = if shell.is_empty() {
            Self::new("if command -v bash >/dev/null 2>&1; then exec bash -lic ")
                .script(self)?
                .text("; else exec sh -lic ")
                .script(self)?
                .text("; fi")
        } else {
            Self::new("exec ").arg(shell)?.text(" -lic ").script(self)?
        };
        // The login shell of the account may not understand `if`, so `sh` gets it as one word.
        Ok(Self::new("exec sh -c ").script(&start)?.0.to_vec())
    }
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use std::io::Write as _;
    #[cfg(unix)]
    use std::process::{Command, Stdio};

    #[cfg(unix)]
    use proptest::prelude::*;

    use super::*;

    #[cfg(unix)]
    fn run_locally(script: &Script) -> std::process::Output {
        let mut child = Command::new("sh")
            .arg("-s")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(&script.for_stdin())
            .unwrap();
        child.wait_with_output().unwrap()
    }

    #[test]
    fn quotes_the_awkward_cases() {
        for (value, word) in [
            ("", "''"),
            ("a b", "'a b'"),
            ("it's", r"'it'\''s'"),
            ("$(x)`y`", "'$(x)`y`'"),
        ] {
            assert_eq!(quote(value).unwrap(), word.as_bytes());
        }
        assert!(quote("a\0b").is_err());
    }

    #[cfg(unix)]
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]
        #[test]
        fn any_bytes_survive_the_shell(value in prop::collection::vec(1_u8.., 0..60)) {
            let script = Script::new("printf %s ").arg(&value).unwrap();
            prop_assert_eq!(run_locally(&script).stdout, value);
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_script_cut_off_half_way_runs_nothing() {
        let whole = Script::new("echo one\necho two").for_stdin();
        // Up to the closing brace; with it the script is complete.
        for length in 0..whole.len() - "} </dev/null\n".len() {
            let cut = Script::default().push(&whole[..length]);
            let mut child = Command::new("sh")
                .arg("-s")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .unwrap();
            child.stdin.take().unwrap().write_all(&cut.0).unwrap();
            let output = child.wait_with_output().unwrap();
            assert!(
                output.stdout.is_empty(),
                "ran something after {length} bytes"
            );
        }
    }

    #[test]
    fn nothing_is_shown_by_debug() {
        let script = Script::new("x ").arg("hunter2").unwrap();
        assert!(!format!("{script:?}").contains("hunter2"));
    }
}
