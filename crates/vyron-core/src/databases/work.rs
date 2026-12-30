//! Quick info, backups and restoring, with the programs of the database itself.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use serde::Deserialize;
use serde_json::Value;
use tokio::io::{AsyncReadExt as _, BufReader};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::{known, read};
use crate::core::{Session, failure};
use crate::docker::Place;
use crate::error::{Error, ErrorCode, Result};
use crate::secret::Secret;
use crate::ssh::{Data, Exit, Script};
use crate::store::{Database, DatabaseLogin, Engine};

const MYSQL: &str = include_str!("mysql.sh");
const REDIS: &str = include_str!("redis.sh");
const MONGO: &str = include_str!("mongo.sh");
const POSTGRES: &str = include_str!("postgres.sh");
/// Between two messages about the progress.
const PAUSE: Duration = Duration::from_millis(500);

/// A backup or restore that is watched while it runs.
#[derive(Debug, Deserialize)]
pub(crate) struct Open {
    database: Value,
    #[serde(flatten)]
    place: Place,
    /// The database inside the server of databases.
    name: String,
    #[serde(flatten)]
    task: Task,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "task", rename_all = "snake_case")]
enum Task {
    /// Into a file on this computer.
    Backup { to: PathBuf },
    /// From a file on this computer, plain or compressed.
    Restore { from: PathBuf },
}

impl Open {
    pub(crate) fn changes(&self) -> bool {
        matches!(self.task, Task::Restore { .. })
    }
}

/// Names that no program could take for an option or an address.
fn check_name(name: &str) -> Result<()> {
    let odd = |c: char| c.is_control() || matches!(c, '=' | '/' | ':' | '\\');
    if name.is_empty() || name.starts_with('-') || name.chars().any(odd) {
        return Err(Error::invalid_input(
            "This name of a database is not supported.",
        ));
    }
    Ok(())
}

/// Defines `beside <action>`, which runs the program where the database is.
fn beside(database: &Database, place: Place, name: &str) -> Result<Script> {
    let (tools, variable, engine_name) = match database.engine {
        Engine::Mysql => (MYSQL, "MYSQL_PWD", "mysql"),
        Engine::Postgres => (POSTGRES, "PGPASSWORD", "postgres"),
        Engine::Mongo => (MONGO, "VYRON_PASSWORD", "mongo"),
        Engine::Redis => (REDIS, "REDISCLI_AUTH", "redis"),
    };
    let (login, user) = match &database.login {
        DatabaseLogin::Password { username, .. } => ("password", username.as_str()),
        DatabaseLogin::Container => ("container", ""),
        DatabaseLogin::System => ("system", ""),
    };
    let mut script = place
        .script("")
        .set("tools", tools)?
        .set("engine_name", engine_name)?
        .set("user", user)?
        .set("name", name)?;
    if let DatabaseLogin::Password {
        password: Some(password),
        ..
    } = &database.login
    {
        script = script
            .text(variable)
            .text("=")
            .arg(password.expose())?
            .text("; export ")
            .text(variable)
            .text("\n");
    }
    // Inside a container and as its administrator the way is a socket, not the network.
    let direct = !database.container.is_empty() || login == "system";
    let (host, port) = if direct {
        ("", 0)
    } else {
        (database.host.as_str(), database.port)
    };
    script = script
        .set("login", login)?
        .set("host", host)?
        .text("port=")
        .number(port)
        .text("\n");
    script = if !database.container.is_empty() {
        script
            .set("container", &database.container)?
            .text("beside() { engine exec -i -e ")
            .text(variable)
            .text(" \"$container\" sh -c \"$tools\" sh \"$1\" \"$login\" \"$host\" \"$port\" \"$user\" \"$name\"; }\n")
    } else if login == "system" && database.engine == Engine::Postgres {
        script.text(
            "if command -v runuser >/dev/null 2>&1; then become='runuser -u postgres --'; else become='sudo -u postgres --'; fi
beside() { (cd / && $become sh -c \"$tools\" sh \"$1\" \"$login\" \"$host\" \"$port\" \"$user\" \"$name\"); }\n",
        )
    } else {
        script.text(
            "beside() { sh -c \"$tools\" sh \"$1\" \"$login\" \"$host\" \"$port\" \"$user\" \"$name\"; }\n",
        )
    };
    Ok(script)
}

/// Whether the script has to run as root.
fn as_root(database: &Database, place: Place) -> bool {
    if database.container.is_empty() {
        database.login == DatabaseLogin::System
    } else {
        place.root
    }
}

/// Adds what to do to the usual failures.
fn explain(error: Error) -> Error {
    let detail = error.detail.clone().unwrap_or_default().to_lowercase();
    if [
        "access denied",
        "authentication failed",
        "no password supplied",
        "noauth",
        "wrongpass",
        "requires authentication",
    ]
    .iter()
    .any(|text| detail.contains(text))
    {
        Error::new(
            ErrorCode::AuthFailed,
            "The database did not accept the login.",
        )
        .with_hint("Check the user and the password under \"Login\".")
        .with_detail(detail)
    } else if detail.contains("server version mismatch") {
        error.with_hint(
            "The backup program of this server is older than the database. Install the matching version, for example postgresql-client-18.",
        )
    } else if detail.contains("not installed here") {
        error.with_hint("Install the client programs of the database on the server.")
    } else {
        error
    }
}

pub(super) async fn info(
    session: &Session,
    database: &Database,
    place: Place,
) -> Result<read::Info> {
    let script = beside(database, place, "")?.text("beside info");
    let text = session
        .job("Look at a database", script)
        .root(as_root(database, place))
        .limit(30)
        .text()
        .await
        .map_err(explain)?;
    Ok(read::info(&text))
}

/// The user and the password a container was started with.
pub(super) async fn login_of_container(
    session: &Session,
    database: &Database,
    place: Place,
) -> Result<(String, Secret)> {
    let script = beside(database, place, "")?.text("beside login");
    let text = session
        .job("Log in to a database", script)
        .root(as_root(database, place))
        .limit(30)
        .text()
        .await?;
    let text = Secret::new(text);
    let (username, password) = text.expose().split_once('\n').unwrap_or_default();
    Ok((username.to_owned(), Secret::new(password)))
}

fn megabytes(bytes: u64) -> String {
    let tenths = bytes / 100_000;
    format!("{}.{} MB", tenths / 10, tenths % 10)
}

/// Says how far it is, but not all the time.
struct Progress {
    output: mpsc::Sender<Vec<u8>>,
    last: std::time::Instant,
    what: &'static str,
}

impl Progress {
    fn new(output: mpsc::Sender<Vec<u8>>, what: &'static str) -> Self {
        Self {
            output,
            last: std::time::Instant::now(),
            what,
        }
    }

    fn at(&mut self, bytes: u64) {
        if self.last.elapsed() >= PAUSE {
            self.last = std::time::Instant::now();
            let text = format!("\r{} {}", megabytes(bytes), self.what);
            let _ = self.output.try_send(text.into_bytes());
        }
    }
}

fn local(error: &std::io::Error) -> Error {
    Error::new(
        ErrorCode::LocalIo,
        "The backup file on this computer could not be read.",
    )
    .with_detail(error.to_string())
}

/// Counts what is read from the file.
struct Counted<R> {
    inner: R,
    read: u64,
    progress: Progress,
}

impl<R: tokio::io::AsyncRead + Unpin> tokio::io::AsyncRead for Counted<R> {
    fn poll_read(
        mut self: std::pin::Pin<&mut Self>,
        context: &mut std::task::Context<'_>,
        buffer: &mut tokio::io::ReadBuf<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        let before = buffer.filled().len();
        let result = std::pin::Pin::new(&mut self.inner).poll_read(context, buffer);
        let size = (buffer.filled().len() - before) as u64;
        self.read += size;
        let read = self.read;
        self.progress.at(read);
        result
    }
}

/// Everything a backup or restore needs, checked before it starts.
pub(crate) struct Worker {
    session: Arc<Session>,
    database: Database,
    open: Open,
}

impl Worker {
    pub(crate) fn new(session: Arc<Session>, mut open: Open) -> Result<Self> {
        check_name(&open.name)?;
        let database = known(&session, open.database.take())?;
        beside(&database, open.place, &open.name)?;
        Ok(Self {
            session,
            database,
            open,
        })
    }

    pub(crate) async fn run(
        self,
        cancel: CancellationToken,
        output: mpsc::Sender<Vec<u8>>,
    ) -> Result<Exit> {
        let script = beside(&self.database, self.open.place, &self.open.name)?;
        let root = as_root(&self.database, self.open.place);
        let done = match &self.open.task {
            Task::Backup { to } => {
                let action = "Back up a database";
                let script = script.text(include_str!("dump.sh"));
                let mut progress = Progress::new(output.clone(), "received");
                let size = self
                    .session
                    .job(action, script)
                    .root(root)
                    .no_limit()
                    .cancel(&cancel)
                    .to_file_with(to, |bytes| progress.at(bytes))
                    .await
                    .map_err(explain)?;
                format!("\r{} saved to {}\n", megabytes(size), to.display())
            }
            Task::Restore { from } => self.restore(script, root, from, &cancel, &output).await?,
        };
        let _ = output.send(done.into_bytes()).await;
        Ok(Exit::Code(0))
    }

    async fn restore(
        &self,
        script: Script,
        root: bool,
        from: &std::path::Path,
        cancel: &CancellationToken,
        output: &mpsc::Sender<Vec<u8>>,
    ) -> Result<String> {
        let action = "Restore a database";
        let mut file = tokio::fs::File::open(from).await.map_err(|e| local(&e))?;
        let mut start = [0; 2];
        let read = file.read(&mut start).await.map_err(|e| local(&e))?;
        if read == 0 {
            return Err(Error::invalid_input("The backup file is empty."));
        }
        let zipped = start == [0x1f, 0x8b];
        let start = std::io::Cursor::new(start[..read].to_vec());
        let content = Counted {
            inner: BufReader::with_capacity(256 * 1024, start.chain(file)),
            read: 0,
            progress: Progress::new(output.clone(), "sent"),
        };
        // Only a file that arrived whole gets its last line.
        let trailer: &[u8] = if zipped || self.database.engine != Engine::Postgres {
            b""
        } else {
            b"\nCOMMIT;\n"
        };
        let script = script
            .set("zipped", if zipped { "yes" } else { "no" })?
            .text(include_str!("load.sh"));
        let result = self
            .session
            .job(action, script)
            .root(root)
            .no_limit()
            .cancel(cancel)
            .data(Data {
                content: Box::new(content),
                trailer,
            })
            .output()
            .await?;
        if !result.exit.is_success() {
            return Err(explain(failure(action, &result)));
        }
        Ok(format!("\rRestored into {}.\n", self.open.name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_cannot_become_options_or_addresses() {
        for good in ["shop", "my shop", "a-b_c", "größe"] {
            assert!(check_name(good).is_ok(), "{good}");
        }
        for bad in ["", "--all", "host=evil", "postgres://x", "a\nb"] {
            assert!(check_name(bad).is_err(), "{bad}");
        }
    }
}
