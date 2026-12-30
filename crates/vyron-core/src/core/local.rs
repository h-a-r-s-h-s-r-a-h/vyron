//! A shell on this computer, for the moments between two servers.

use std::io::{Read as _, Write as _};
use std::sync::{Arc, Mutex};

use portable_pty::{ChildKiller, CommandBuilder, MasterPty, PtySize, native_pty_system};
use tokio::sync::mpsc;

use super::take;
use crate::error::{Error, ErrorCode, Result};
use crate::ssh::{Exit, Input};

/// Stands where the id of a server stands for everything else.
pub(super) const HERE: &str = "here";

const fn size(columns: u16, rows: u16) -> PtySize {
    PtySize {
        rows,
        cols: columns,
        pixel_width: 0,
        pixel_height: 0,
    }
}

/// Without the parts of a list that lie in `folder`; nothing when no part is left.
fn outside(value: &str, folder: &str) -> Option<String> {
    let parts: Vec<_> = value
        .split(':')
        .filter(|part| !part.starts_with(folder))
        .collect();
    (!parts.iter().all(|part| part.is_empty())).then(|| parts.join(":"))
}

fn shell() -> CommandBuilder {
    let mut shell = if cfg!(windows) {
        CommandBuilder::new("powershell.exe")
    } else {
        // The shell of the user, as a login shell.
        CommandBuilder::new_default_prog()
    };
    shell.env("TERM", "xterm-256color");
    shell.env("COLORTERM", "truecolor");
    // An AppImage points programs to its own libraries, which breaks those of the system.
    if let Ok(folder) = std::env::var("APPDIR")
        && !folder.is_empty()
    {
        for (name, value) in std::env::vars() {
            if !value.contains(&folder) {
                continue;
            }
            match outside(&value, &folder) {
                Some(value) => shell.env(&name, value),
                None => shell.env_remove(&name),
            }
        }
    }
    shell
}

/// Ends the shell when nobody waits for it any more.
struct Leash(Box<dyn ChildKiller + Send + Sync>);

impl Drop for Leash {
    fn drop(&mut self) {
        // It has mostly ended already.
        let _ = self.0.kill();
    }
}

/// Starts the shell. Its output waits when the interface falls behind.
pub(super) fn start(
    (columns, rows): (u16, u16),
    mut input: mpsc::UnboundedReceiver<Input>,
) -> Result<(
    impl Future<Output = Result<Exit>> + Send + 'static,
    mpsc::Receiver<Vec<u8>>,
)> {
    let failed = |error: String| {
        Error::new(
            ErrorCode::LocalIo,
            "The terminal of this computer could not be opened.",
        )
        .with_detail(error)
    };
    let pair = native_pty_system()
        .openpty(size(columns, rows))
        .map_err(|error| failed(error.to_string()))?;
    let mut child = pair
        .slave
        .spawn_command(shell())
        .map_err(|error| failed(error.to_string()))?;
    // Only the shell holds it, or its end would not be noticed.
    drop(pair.slave);
    let mut leash = Leash(child.clone_killer());
    let mut reader = pair
        .master
        .try_clone_reader()
        .map_err(|error| failed(error.to_string()))?;
    let mut writer = pair
        .master
        .take_writer()
        .map_err(|error| failed(error.to_string()))?;
    let master: Arc<Mutex<Option<Box<dyn MasterPty + Send>>>> =
        Arc::new(Mutex::new(Some(pair.master)));

    let (output, from_shell) = mpsc::channel(16);
    tokio::task::spawn_blocking(move || {
        let mut buffer = vec![0; 32 * 1024];
        while let Ok(read) = reader.read(&mut buffer)
            && read > 0
            && output.blocking_send(buffer[..read].to_vec()).is_ok()
        {}
    });
    let sized = master.clone();
    let mut killer = child.clone_killer();
    tokio::task::spawn_blocking(move || {
        while let Some(event) = input.blocking_recv() {
            match event {
                Input::Bytes(bytes) => {
                    if writer.write_all(&bytes).is_err() {
                        break;
                    }
                }
                Input::Resize { columns, rows } => {
                    if let Some(master) = take(&sized).as_ref() {
                        let _ = master.resize(size(columns, rows));
                    }
                }
                Input::HangUp => {
                    let _ = killer.kill();
                    break;
                }
            }
        }
    });
    let run = async move {
        let ended = tokio::task::spawn_blocking(move || child.wait()).await;
        // Windows ends the output only when the terminal itself is gone.
        take(&master).take();
        let status = ended
            .map_err(|_| Error::internal("The terminal stopped unexpectedly."))?
            .map_err(|error| failed(error.to_string()))?;
        let _ = &mut leash;
        Ok(Exit::Code(
            i32::try_from(status.exit_code()).unwrap_or(i32::MAX),
        ))
    };
    Ok((run, from_shell))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_lose_the_parts_of_an_appimage() {
        assert_eq!(
            outside("/tmp/m/usr/bin:/usr/bin:/bin", "/tmp/m").as_deref(),
            Some("/usr/bin:/bin")
        );
        assert_eq!(outside("/tmp/m/usr/lib:", "/tmp/m"), None);
    }

    #[cfg(unix)]
    #[tokio::test(flavor = "multi_thread")]
    async fn a_shell_answers_resizes_and_ends() {
        let (send, input) = mpsc::unbounded_channel();
        let (run, mut output) = start((80, 24), input).unwrap();
        let run = tokio::spawn(run);
        send.send(Input::Resize {
            columns: 97,
            rows: 31,
        })
        .unwrap();
        send.send(Input::Bytes(
            b"echo $((40 + 2))-$(stty size)-$TERM; exit 3\n".to_vec(),
        ))
        .unwrap();
        let mut said = Vec::new();
        while let Some(bytes) = output.recv().await {
            said.extend(bytes);
        }
        let said = String::from_utf8_lossy(&said);
        assert!(said.contains("42-31 97-xterm-256color"), "{said}");
        assert_eq!(run.await.unwrap().unwrap(), Exit::Code(3));
    }

    /// The console of Windows asks where the text starts before it shows anything.
    #[cfg(windows)]
    const HERE_IT_STARTS: &[u8] = b"\x1b[1;1R";

    #[cfg(windows)]
    #[tokio::test(flavor = "multi_thread")]
    async fn a_shell_answers_and_ends() {
        let (send, input) = mpsc::unbounded_channel();
        let (run, mut output) = start((97, 31), input).unwrap();
        let run = tokio::spawn(run);
        send.send(Input::Bytes(HERE_IT_STARTS.to_vec())).unwrap();
        send.send(Input::Bytes(
            b"\"$(40 + 2)-$($Host.UI.RawUI.WindowSize.Width)-$env:TERM\"; exit 3\r".to_vec(),
        ))
        .unwrap();
        let mut said = Vec::new();
        let listen = async {
            while let Some(bytes) = output.recv().await {
                said.extend(bytes);
            }
        };
        let ended = tokio::time::timeout(std::time::Duration::from_secs(60), listen).await;
        let said = String::from_utf8_lossy(&said);
        assert!(ended.is_ok(), "it did not end: {said}");
        assert!(said.contains("42-97-xterm-256color"), "{said}");
        assert_eq!(run.await.unwrap().unwrap(), Exit::Code(3));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn closing_ends_the_shell() {
        let (send, input) = mpsc::unbounded_channel();
        let (run, mut output) = start((80, 24), input).unwrap();
        let run = tokio::spawn(run);
        #[cfg(windows)]
        send.send(Input::Bytes(HERE_IT_STARTS.to_vec())).unwrap();
        output.recv().await.unwrap();
        send.send(Input::HangUp).unwrap();
        let drain = async { while output.recv().await.is_some() {} };
        let wait = std::time::Duration::from_secs(20);
        tokio::time::timeout(wait, drain).await.unwrap();
        tokio::time::timeout(wait, run)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
    }
}
