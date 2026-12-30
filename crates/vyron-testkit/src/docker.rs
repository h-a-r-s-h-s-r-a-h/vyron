//! Thin wrapper around the `docker` command line.

use std::fmt;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock, PoisonError};

/// Label put on every container, image and network the rig creates.
pub(crate) const LABEL: &str = "vyron-test=1";
/// The one user-defined network all rig containers join, so they can reach
/// each other by name.
pub(crate) const NETWORK: &str = "vyron-test-net";

/// Why a rig operation failed.
#[derive(Debug)]
pub enum RigError {
    /// The `docker` command is missing or the daemon does not answer.
    DockerUnavailable(String),
    /// A `docker` command ran and failed.
    Command {
        command: String,
        status: Option<i32>,
        stderr: String,
    },
    /// A container did not become ready in time.
    Timeout(String),
    /// Anything else (I/O, unexpected output).
    Other(String),
}

impl fmt::Display for RigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DockerUnavailable(why) => write!(f, "docker is not available: {why}"),
            Self::Command {
                command,
                status,
                stderr,
            } => {
                write!(
                    f,
                    "`{command}` failed (status {status:?}): {}",
                    stderr.trim()
                )
            }
            Self::Timeout(what) => write!(f, "timed out waiting for {what}"),
            Self::Other(what) => f.write_str(what),
        }
    }
}

impl std::error::Error for RigError {}

impl From<std::io::Error> for RigError {
    fn from(error: std::io::Error) -> Self {
        Self::Other(error.to_string())
    }
}

/// Result of running a script inside a container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecOutput {
    pub status: i32,
    pub stdout: String,
    pub stderr: String,
}

impl ExecOutput {
    pub fn success(&self) -> bool {
        self.status == 0
    }

    /// Returns standard output, or an error that includes standard error.
    pub fn into_stdout(self) -> Result<String, RigError> {
        if self.success() {
            Ok(self.stdout)
        } else {
            Err(RigError::Command {
                command: "script in container".to_owned(),
                status: Some(self.status),
                stderr: self.stderr,
            })
        }
    }
}

/// Runs `docker <args>` and returns its standard output.
pub(crate) fn run(args: &[&str]) -> Result<String, RigError> {
    let output = Command::new("docker")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| RigError::DockerUnavailable(error.to_string()))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(RigError::Command {
            command: format!("docker {}", args.join(" ")),
            status: output.status.code(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }
}

/// Runs `docker <args>` with `input` on standard input; never fails on a
/// non-zero exit status (the status is part of the result).
pub(crate) fn run_with_input(args: &[&str], input: &[u8]) -> Result<ExecOutput, RigError> {
    let mut child = Command::new("docker")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| RigError::DockerUnavailable(error.to_string()))?;
    if let Some(mut stdin) = child.stdin.take() {
        // A script that exits early closes the pipe; that is not an error here.
        let _ = stdin.write_all(input);
    }
    let output = child.wait_with_output()?;
    Ok(ExecOutput {
        status: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}

/// Whether a Docker daemon answers. Checked once per process.
pub(crate) fn daemon_status() -> &'static Result<(), String> {
    static STATUS: OnceLock<Result<(), String>> = OnceLock::new();
    STATUS.get_or_init(|| match run(&["version", "--format", "{{.Server.Os}}"]) {
        Ok(system) if system.trim() == "linux" => Ok(()),
        // Docker on Windows can be set to containers of Windows.
        Ok(system) => Err(format!(
            "the test servers need Linux containers, docker runs those of {:?}",
            system.trim()
        )),
        Err(error) => Err(error.to_string()),
    })
}

/// Folder that holds the image definitions (`crates/vyron-testkit/docker`).
fn image_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("docker")
}

/// FNV-1a over the sorted file names and contents of a build context, so an
/// image is rebuilt exactly when its definition changes.
fn context_hash(dir: &Path) -> Result<String, RigError> {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    entries.sort();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |bytes: &[u8]| {
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    for path in entries {
        if path.is_file() {
            feed(
                path.file_name()
                    .map(|name| name.as_encoded_bytes())
                    .unwrap_or_default(),
            );
            feed(&[0]);
            feed(&fs::read(&path)?);
            feed(&[0]);
        }
    }
    Ok(format!("{hash:016x}"))
}

/// Builds the rig image `name` (a folder under `docker/`) unless an image for
/// the current definition already exists. Returns the image tag.
pub(crate) fn ensure_image(name: &str) -> Result<String, RigError> {
    // Tests in one process run in parallel; build each image only once.
    static BUILDING: Mutex<()> = Mutex::new(());
    let _guard = BUILDING.lock().unwrap_or_else(PoisonError::into_inner);

    let dir = image_root().join(name);
    let repository = format!("vyron-test/{name}");
    let tag = format!("{repository}:{}", context_hash(&dir)?);
    if run(&["image", "inspect", "--format", "{{.Id}}", &tag]).is_ok() {
        return Ok(tag);
    }
    let dir_text = dir.to_string_lossy();
    run(&["build", "--quiet", "--tag", &tag, &dir_text])?;

    // Drop images built from earlier versions of this definition. Only tags of
    // this exact rig repository are touched; one still in use stays (the
    // removal simply fails).
    if let Ok(listing) = run(&[
        "images",
        "--format",
        "{{.Repository}}:{{.Tag}}",
        &repository,
    ]) {
        for old in listing.lines().map(str::trim) {
            if old != tag && old.starts_with(&format!("{repository}:")) {
                let _ = run(&["rmi", old]);
            }
        }
    }
    Ok(tag)
}

/// Creates the shared rig network if it does not exist yet.
pub(crate) fn ensure_network() -> Result<(), RigError> {
    static DONE: OnceLock<Result<(), String>> = OnceLock::new();
    DONE.get_or_init(|| {
        if run(&["network", "inspect", "--format", "{{.Id}}", NETWORK]).is_ok() {
            return Ok(());
        }
        match run(&["network", "create", "--label", LABEL, NETWORK]) {
            Ok(_) => Ok(()),
            // Another test process may have created it a moment ago.
            Err(_) if run(&["network", "inspect", "--format", "{{.Id}}", NETWORK]).is_ok() => {
                Ok(())
            }
            Err(error) => Err(error.to_string()),
        }
    })
    .clone()
    .map_err(RigError::Other)
}

/// Removes rig containers left behind by test processes that no longer exist.
/// Only containers carrying the rig label are ever considered.
pub(crate) fn remove_stale_containers() {
    static DONE: OnceLock<()> = OnceLock::new();
    DONE.get_or_init(|| {
        let Ok(listing) = run(&[
            "ps",
            "-a",
            "--filter",
            &format!("label={LABEL}"),
            "--format",
            "{{.Names}}\t{{.Label \"vyron-test.pid\"}}",
        ]) else {
            return;
        };
        for line in listing.lines() {
            let Some((name, pid)) = line.split_once('\t') else {
                continue;
            };
            let Ok(pid) = pid.trim().parse::<u32>() else {
                continue;
            };
            if pid != std::process::id() && !process_is_alive(pid) {
                let _ = run(&["rm", "-f", name]);
            }
        }
    });
}

#[cfg(target_os = "linux")]
fn process_is_alive(pid: u32) -> bool {
    Path::new(&format!("/proc/{pid}")).exists()
}

#[cfg(not(target_os = "linux"))]
fn process_is_alive(_pid: u32) -> bool {
    // Without a cheap portable check, assume it is alive and leave it alone.
    true
}
